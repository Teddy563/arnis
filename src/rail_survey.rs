//! What lies round a One World area as far as its rail tunnels and underground stations read it.
//! A station's floor comes from all the ground over it and the halls stacked with it, and a
//! tunnel's grade from the stations either side, so an area that saw only its own margin would
//! lay other levels than its neighbour does.

use crate::args::Args;
use crate::coordinate_system::cartesian::{XZBBox, XZPoint};
use crate::coordinate_system::geographic::LLBBox;
use crate::element_processing::rail_track::{TrackLevel, TunnelBore};
use crate::element_processing::railways::{self, is_rail_tunnel};
use crate::element_processing::stations::passages::marked;
use crate::element_processing::stations::{self, StationIndex};
use crate::element_processing::waterways::ChannelShape;
use crate::element_processing::{bridge_styles, bridges, highways};
use crate::floodfill_cache::{CoordinateBitmap, FloodFillCache};
use crate::ground::Ground;
use crate::osm_parser::ProcessedElement;
use crate::projection::ProjectionSpec;
use crate::water_depth::BigWaterField;
use crate::world_editor::{WorldEditor, WorldFormat};
use fnv::{FnvHashMap, FnvHashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// Blocks past an area its survey reaches: the regions all round it whole, and a halo of theirs.
const REACH: i32 = 512 + 96;

pub struct RailSurvey {
    pub area: XZBBox,
    pub llbbox: LLBBox,
    pub elements: Vec<ProcessedElement>,
    pub ground: Arc<Ground>,
    pub water: Arc<BigWaterField>,
    /// Buildings, Overture's among them, which no stair comes up in.
    pub houses: CoordinateBitmap,
}

/// Whether anything under the ground here takes its level from further away. The browser build
/// is handed only the tiles of its own area and plans from those.
#[allow(unexpected_cfgs)]
pub fn wanted(elements: &[ProcessedElement]) -> bool {
    !cfg!(feature = "lite")
        && elements
            .iter()
            .any(|e| matches!(e, ProcessedElement::Way(w) if is_rail_tunnel(&w.tags)))
}

/// Reads the map, the ground and the water round `own`, the area a One World run writes.
/// `prewarm` calls it for the cache alone.
pub fn read(args: &Args, own: &XZBBox, built: &LLBBox) -> Result<RailSurvey, String> {
    read_from(args, own, built, || {})
}

/// `read`, waiting in `settled` for the floor of the world once its own ground is read.
fn read_from(
    args: &Args,
    own: &XZBBox,
    built: &LLBBox,
    settled: impl FnOnce(),
) -> Result<RailSurvey, String> {
    let area = XZBBox::rect_from_min_max(
        own.min_x() - REACH,
        own.min_z() - REACH,
        own.max_x() + REACH,
        own.max_z() + REACH,
    )?;
    let spec = ProjectionSpec::from_args(args);
    let llbbox = crate::projection::llbbox_for_rect(&spec.mercator(built), &area)?;
    let map = || -> Result<(Vec<ProcessedElement>, XZBBox), String> {
        let raw = crate::retrieve_data::fetch_osm_data(
            llbbox,
            args.scale,
            false,
            args.downloader.as_str(),
            None,
            &args.osm_tiles_url,
            !args.no_tile_archive,
            crate::osm_pbf::Source::from_args(args).as_ref(),
        )
        .map_err(|e| e.to_string())?;
        let (mut elements, area, ..) = crate::osm_parser::parse_osm_data(raw, llbbox, false, &spec);
        crate::osm_parser::sort_by_priority(&mut elements);
        if args.regional_style == crate::regional_style::RegionalStyle::On {
            crate::land_cover::area_channels::leave_out_lines_in_areas(&mut elements, &area);
        }
        Ok((elements, area))
    };
    let (map, mut ground) = std::thread::scope(|s| {
        let map = s.spawn(map);
        let ground = crate::ground::ground_around(args, &llbbox);
        (
            map.join().unwrap_or_else(|p| std::panic::resume_unwind(p)),
            ground,
        )
    });
    let (mut elements, area) = map?;
    settled();
    // The ground's own passes, in the order the run gives them.
    let width_cap = args.water.water_detail.channel_width_cap(args.scale);
    ground.drop_unmapped_water(
        &elements,
        &area,
        args.scale,
        width_cap,
        Some(REACH),
        &spec.latitude_of_row(args.bbox),
    );
    ground.level_walled_basins(&elements, &area, args);
    ground.pipe_channels_under_roads(&elements, &area, args);
    ground.apply_osm_water_override(&elements, &area, args.scale, width_cap);
    let regional = args.regional_style == crate::regional_style::RegionalStyle::On;
    ground.apply_osm_land_override(&elements, &area, args.scale, width_cap, regional);
    ground.apply_bridge_land_cover_repair(&elements, &area, args.scale);
    let roads_at_grade = ground.take_roads_at_grade();
    let stills =
        crate::element_processing::water_areas::prescan_still_surfaces(&elements, &ground, &area);
    let mut water = crate::water_depth::compute_big_water_field(
        &ground,
        &area,
        &stills,
        args.water.water_detail,
        args.scale,
    );
    water.pipe_channels_under(roads_at_grade);
    if args.water.water_bed == crate::water_depth::WaterBed::Vanilla {
        water.make_vanilla(
            &ground,
            (area.min_x(), area.min_z()),
            &elements,
            &crate::landmarks::standing(&area, llbbox, args),
            crate::water_depth::BedOptions {
                latitude: crate::mini_earth::centre(built).0,
                scale: args.scale,
                calm: args.regional_style == crate::regional_style::RegionalStyle::On,
                ..args
                    .water
                    .bed_options(args.crust.map(|n| (n, args.crust_bedrock)))
            },
        );
    } else {
        water.limit_depth(args.water.water_max_depth);
    }
    // The banks of built waters stand as high as the run draws them.
    if regional && args.water.water_bed == crate::water_depth::WaterBed::Vanilla {
        let p = spec.mercator(built);
        let geo = |x: i32, z: i32| {
            (
                p.lat_for_z(f64::from(z) + 0.5),
                p.lon_for_x(f64::from(x) + 0.5),
            )
        };
        let channels = ChannelShape {
            scale: args.scale,
            width_cap,
            roads_at_grade: water.roads_at_grade(),
        };
        let edges = crate::water_depth::edges::raise_banks(
            &mut ground,
            &elements,
            &area,
            channels,
            Some(&water),
            geo,
        );
        if let Some(edges) = edges {
            water.set_edges(edges);
        }
    }
    water.set_river_bed(crate::river_bed::compute_river_bed_field(
        args.water.river_bed,
        &elements,
        &ground,
        &water,
        &area,
        &spec.clip_bbox(&area),
        args.scale,
        ChannelShape {
            scale: args.scale,
            width_cap,
            roads_at_grade: water.roads_at_grade(),
        },
    ));
    let ground = Arc::new(ground);
    stations::passages::mark(&mut elements, &area, |x, z| {
        ground.level(XZPoint::new(x - area.min_x(), z - area.min_z()))
    });
    elements.retain(|e| !args.road_detail.drops_element(e));
    let mut built: Vec<ProcessedElement> = elements
        .iter()
        .filter(|e| crate::mode_filter::is_building_element(e.kind(), e.tags()))
        .cloned()
        .collect();
    if args.overture {
        let overture =
            crate::overture::fetch_overture_buildings(&llbbox, &spec, args.overture_source, false);
        built.extend(overture.elements);
    }
    let houses = FloodFillCache::precompute(&built, args.timeout.as_ref())
        .collect_building_and_wall_footprints(&built, &area, None)
        .0;
    Ok(RailSurvey {
        area,
        llbbox,
        elements,
        ground,
        water: Arc::new(water),
        houses,
    })
}

/// What a run takes from its survey.
pub struct Planned {
    pub laid_levels: FnvHashMap<u64, TrackLevel>,
    pub tunnels: FnvHashMap<u64, TunnelBore>,
    pub stations: StationIndex,
}

impl RailSurvey {
    fn plan(&self, args: &Args, format: WorldFormat) -> Planned {
        let mut e = WorldEditor::new_with_format_and_name(
            PathBuf::new(),
            &self.area,
            self.llbbox,
            format,
            None,
            None,
            false,
        );
        e.set_ground(Arc::clone(&self.ground));
        e.set_ground_origin(self.area.min_x(), self.area.min_z());
        e.set_water_field(Arc::clone(&self.water));
        let laid_levels = railways::laid_levels(&self.elements, &e, &self.area, args.scale);
        let mut joins =
            railways::RailJoins::build(&self.elements, |way| laid_levels.get(&way.id).copied());
        joins.plan_by_region();
        let outlines = bridge_styles::BridgeOutlineIndex::build(&self.elements);
        let connectivity = highways::build_highway_connectivity_map(&self.elements);
        let bridges = bridges::BridgeStructureMap::build(
            &self.elements,
            &e,
            &connectivity,
            &outlines,
            args.scale,
        );
        let roads = highways::collect_road_and_carriageway_coords(
            &self.elements,
            &e,
            &self.area,
            args.scale,
            args.water.water_detail,
            &self.houses,
            false,
            Some(&bridges),
        );
        e.set_carriageway(Arc::new(roads.carriageways));
        macro_rules! survey_inputs {
            () => {
                stations::StationInputs {
                    editor: &e,
                    xzbbox: &self.area,
                    bridges: &bridges,
                    building_footprints: &self.houses,
                    road_mask: &roads.roads,
                    rail_joins: &joins,
                    scale: args.scale,
                    timeout: args.timeout.as_ref(),
                    underground: true,
                    roofs: false,
                    skips: &Default::default(),
                }
            };
        }
        let around = Arc::new(stations::StationIndex::build(
            &self.elements,
            &survey_inputs!(),
        ));
        e.set_stations(Arc::clone(&around));
        let tunnels = railways::plan_rail_tunnels(&self.elements, &e, &joins);
        joins.set_tunnels(tunnels.clone());
        let ends = highways::collect_tunnel_internal_endpoints(&self.elements, &self.area);
        let mut portals =
            highways::collect_tunnel_portals(&self.elements, &e, &bridges, &ends, args.scale);
        portals.plan_bores(&self.elements, &e, &ends, args.scale, Some(&self.area));
        around.lay_passages(&self.elements, &survey_inputs!(), &portals);
        drop(e);
        Planned {
            laid_levels,
            tunnels,
            stations: Arc::into_inner(around).expect("only the editor shared it"),
        }
    }
}

/// A survey under way on a thread of its own, or made where it is asked for.
pub enum Survey {
    Early(Early),
    Read(Box<RailSurvey>),
}

/// The survey `start` began for the area `own` within `built`.
pub struct Early {
    own: [i32; 4],
    built: LLBBox,
    foot_tunnels: Receiver<Result<FnvHashSet<u64>, String>>,
    settled: Sender<()>,
    /// The plan waits for this.
    go: Sender<WorldFormat>,
    planned: JoinHandle<Option<Planned>>,
}

static EARLY: Mutex<Option<Early>> = Mutex::new(None);

fn corners(own: &XZBBox) -> [i32; 4] {
    [own.min_x(), own.min_z(), own.max_x(), own.max_z()]
}

/// Begins the survey of `own` beside the run, for `Survey::of` to take up.
pub fn start(args: Arc<Args>, own: XZBBox, built: LLBBox) {
    let (marks, foot_tunnels) = channel();
    let (settled, floor) = channel();
    let (go, gone) = channel();
    // As the run sets them itself, which may not have come to it yet.
    crate::water_depth::set_crossing_carve(args.water.carve_depth(args.scale));
    crate::biome::set_vanilla_water(args.water.water_bed == crate::water_depth::WaterBed::Vanilla);
    let corners = corners(&own);
    let planned = std::thread::spawn(move || {
        let survey = read_all(&args, &own, &built, || {
            let _ = floor.recv();
        });
        let _ = marks.send(
            survey
                .as_ref()
                .map(|s| marked(&s.elements))
                .map_err(Clone::clone),
        );
        // A run that has no use for it hangs up.
        let format = gone.recv().ok()?;
        Some(survey.ok()?.plan(&args, format))
    });
    *EARLY.lock().unwrap_or_else(|p| p.into_inner()) = Some(Early {
        own: corners,
        built,
        foot_tunnels,
        settled,
        go,
        planned,
    });
}

/// Tells a survey under way that the run's own ground has set the floor of the world.
pub fn ground_settled() {
    if let Some(early) = &*EARLY.lock().unwrap_or_else(|p| p.into_inner()) {
        let _ = early.settled.send(());
    }
}

/// `read`, or an error where the cache lacks something it needs.
fn read_all(
    args: &Args,
    own: &XZBBox,
    built: &LLBBox,
    settled: impl FnOnce(),
) -> Result<RailSurvey, String> {
    let survey = read_from(args, own, built, settled)?;
    let missing = crate::net::offline_misses();
    if !missing.is_empty() {
        let what: Vec<String> = missing.into_iter().map(|(what, _)| what).collect();
        return Err(format!("Not in the cache yet: {}.", what.join(", ")));
    }
    Ok(survey)
}

impl Survey {
    pub fn of(args: &Args, own: &XZBBox, built: &LLBBox) -> Result<Self, String> {
        let early = EARLY.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(early) = early.filter(|e| e.own == corners(own) && e.built == *built) {
            return Ok(Survey::Early(early));
        }
        read_all(args, own, built, || {}).map(|s| Survey::Read(Box::new(s)))
    }

    /// Lets the plan begin: the run has settled its palettes and streets.
    pub fn let_plan(&self, format: WorldFormat) {
        if let Survey::Early(early) = self {
            let _ = early.go.send(format);
        }
    }

    /// The foot tunnels one goes down to by stairs.
    pub fn foot_tunnels(&self) -> Result<FnvHashSet<u64>, String> {
        match self {
            Survey::Early(early) => {
                let lost = |_| Err("the survey round the rail tunnels failed".to_string());
                early.foot_tunnels.recv().unwrap_or_else(lost)
            }
            Survey::Read(survey) => Ok(marked(&survey.elements)),
        }
    }

    pub fn planned(self, args: &Args, format: WorldFormat) -> Result<Planned, String> {
        match self {
            Survey::Early(early) => {
                let lost = || "the plan of the rail tunnels failed".to_string();
                early.planned.join().ok().flatten().ok_or_else(lost)
            }
            Survey::Read(survey) => Ok(survey.plan(args, format)),
        }
    }
}

/// `wanted` before the map is parsed: a rail tunnel somewhere over `area`.
pub fn wanted_by(raw: &crate::osm_parser::OsmData, area: &LLBBox) -> bool {
    let tunnels: Vec<_> = raw
        .elements()
        .iter()
        .filter(|e| e.r#type == "way" && e.tags.as_ref().is_some_and(is_rail_tunnel))
        .collect();
    if tunnels.is_empty() {
        return false;
    }
    let at: fnv::FnvHashMap<u64, (f64, f64)> = raw
        .elements()
        .iter()
        .filter_map(|e| Some((e.id, (e.lat?, e.lon?))))
        .collect();
    tunnels.iter().any(|w| {
        let ends = w.nodes.iter().flatten().filter_map(|id| at.get(id));
        let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        for &(lat, lon) in ends {
            lo = (lo.0.min(lat), lo.1.min(lon));
            hi = (hi.0.max(lat), hi.1.max(lon));
        }
        lo.0 <= area.max().lat()
            && hi.0 >= area.min().lat()
            && lo.1 <= area.max().lng()
            && hi.1 >= area.min().lng()
    })
}
