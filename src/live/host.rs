//! Live mode on Paper and Leaf. The server makes its own world through the Arnis Live plugin;
//! Arnis builds tiles for it. The two talk through files in the world's `arnis_live` folder:
//! the plugin writes `state.json` (players, regions it waits for), Arnis writes `host.json`
//! (spawn, a teleport) and `tiles/r.X.Z.alt`. Nothing listens on any port for this.

use super::flavor::{self, ServerKind};
use super::*;
use std::sync::atomic::AtomicU64;

pub const HANDOVER: &str = "arnis_live";
/// A state file older than this is from a server that is gone.
const STATE_STALE: Duration = Duration::from_secs(15);

#[derive(Deserialize, Default)]
#[serde(default)]
struct State {
    players: Vec<StatePlayer>,
    need: Vec<(i32, i32)>,
    /// The server's view distance, in chunks.
    view: u32,
}

#[derive(Deserialize)]
struct StatePlayer {
    name: String,
    x: f64,
    z: f64,
    /// Whether the player is in the generated world.
    #[serde(default)]
    here: bool,
}

#[derive(Serialize)]
struct HostFile<'a> {
    format: u16,
    spawn: (i32, i32),
    teleport: Option<Jump>,
    /// Regions that cannot be built.
    blocked: &'a [(i32, i32)],
    /// Counts up when the server should read the data packs again.
    reload: u64,
}

#[derive(Serialize, Clone, Copy)]
struct Jump {
    id: u64,
    x: f64,
    z: f64,
}

/// The tiles side of the hand-over.
pub(super) struct Handover {
    world_dir: PathBuf,
    dir: PathBuf,
    proj: crate::projection::WebMercatorProjection,
    workers: tiles::Workers,
    spawn: (i32, i32),
    pub(super) ready: HashSet<(i32, i32)>,
    failures: HashMap<(i32, i32), (u32, Instant)>,
    blocked: Vec<(i32, i32)>,
    players: HashMap<String, Player>,
    jump: Option<Jump>,
    pub(super) infinite: bool,
    new_places: bool,
    reload: u64,
    reloaded: Instant,
    pub(super) error: Option<String>,
}

/// The regions that already have a tile, or had one the server has saved since.
fn tiles_on_disk(dir: &Path) -> HashSet<(i32, i32)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return HashSet::new();
    };
    entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let mut parts = name.strip_prefix("r.")?.split('.');
            let at = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
            matches!(parts.next()?, "alt" | "done").then_some(at)
        })
        .collect()
}

impl Handover {
    pub(super) fn new(
        world_dir: &Path,
        proj: crate::projection::WebMercatorProjection,
        workers: tiles::Workers,
        spawn: (i32, i32),
    ) -> Result<Self, String> {
        let dir = world_dir.join(HANDOVER);
        fs::create_dir_all(dir.join("tiles")).map_err(|e| format!("{}: {e}", dir.display()))?;
        // Left by a server of an earlier session.
        let _ = fs::remove_file(dir.join("state.json"));
        let _ = fs::remove_file(dir.join(leftover::STOP));
        let host = Self {
            ready: tiles_on_disk(&dir.join("tiles")),
            world_dir: world_dir.to_path_buf(),
            dir,
            proj,
            workers,
            spawn,
            failures: HashMap::new(),
            blocked: Vec::new(),
            players: HashMap::new(),
            jump: None,
            infinite: false,
            new_places: false,
            reload: 0,
            reloaded: Instant::now(),
            error: None,
        };
        host.write_host();
        Ok(host)
    }

    pub(super) fn folder(&self) -> &Path {
        &self.dir
    }

    fn write_host(&self) {
        let file = HostFile {
            format: tile_pack::FORMAT,
            spawn: self.spawn,
            teleport: self.jump,
            blocked: &self.blocked,
            reload: self.reload,
        };
        if let Ok(text) = serde_json::to_vec(&file) {
            if let Err(e) =
                crate::world_utils::replace_file_atomically(&self.dir.join("host.json"), &text)
            {
                eprintln!("[live] {e}");
            }
        }
    }

    /// Has the server read "Arnis Go" again when new places joined it, not too often: a
    /// reload costs the server a moment.
    fn reload_places(&mut self) {
        if self.new_places && self.reloaded.elapsed() >= super::PLACES_RELOAD {
            self.new_places = false;
            self.reloaded = Instant::now();
            self.reload += 1;
            self.write_host();
        }
    }

    pub(super) fn jump(&mut self, id: u64, x: f64, z: f64) {
        self.jump = Some(Jump { id, x, z });
        self.write_host();
    }

    fn state(&self) -> State {
        let path = self.dir.join("state.json");
        let fresh = fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age < STATE_STALE);
        if !fresh {
            return State::default();
        }
        fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// Reads where the players are; returns the view distance the server runs.
    fn follow(&mut self, state: &State, now: Instant) {
        self.players
            .retain(|name, _| state.players.iter().any(|p| p.here && p.name == *name));
        for s in state.players.iter().filter(|p| p.here) {
            let p = self.players.entry(s.name.clone()).or_insert(Player {
                x: s.x,
                y: 0.0,
                z: s.z,
                vx: 0.0,
                vz: 0.0,
                seen: now,
                last_safe: None,
                told: None,
                heading: None,
            });
            let dt = now.duration_since(p.seen).as_secs_f64();
            if dt < 0.5 {
                continue;
            }
            (p.vx, p.vz) = ((s.x - p.x) / dt, (s.z - p.z) / dt);
            // A jump is no speed.
            if p.vx.hypot(p.vz) > 100.0 {
                (p.vx, p.vz) = (0.0, 0.0);
            }
            (p.x, p.z, p.seen) = (s.x, s.z, now);
            let speed = p.vx.hypot(p.vz);
            if speed >= HEADING_SPEED {
                p.heading = Some(((p.vx / speed, p.vz / speed), now));
            }
        }
    }

    /// The regions to build, most urgent first: what the server waits for, then `first`,
    /// then around the players and where they are going.
    fn wanted(&self, state: &State, first: &[(i32, i32)], now: Instant) -> Vec<(i32, i32)> {
        let view = state.view.clamp(4, 32) as i32;
        // The plugin holds players `view + 3` chunks from land without a tile.
        let reach = f64::from((view + 5) * 16) + 512.0;
        let movers: Vec<plan::Mover> = self
            .players
            .values()
            .map(|p| {
                let (vx, vz) = p.lead(now);
                plan::Mover {
                    x: p.x,
                    z: p.z,
                    vx,
                    vz,
                }
            })
            .collect();
        let mut wanted: Vec<(i32, i32)> = Vec::new();
        for r in state
            .need
            .iter()
            .chain(first)
            .copied()
            .chain(plan::wanted_regions(&movers, reach, 15.0))
        {
            if !wanted.contains(&r) {
                wanted.push(r);
            }
        }
        wanted
    }

    /// Takes in finished tiles and starts the next ones.
    pub(super) fn tick(&mut self, first: &[(i32, i32)], wait: Duration) {
        let now = Instant::now();
        let state = self.state();
        self.follow(&state, now);
        self.reload_places();
        while let Some(done) = self.workers.try_recv() {
            self.publish(done);
        }
        for r in self.wanted(&state, first, now) {
            let Some(w) = self.workers.idle() else { break };
            if self.ready.contains(&r)
                || self.workers.is_running(r)
                || self.blocked.contains(&r)
                || self.failures.get(&r).is_some_and(|f| now < f.1)
            {
                continue;
            }
            match tiles::region_bbox(&self.proj, r.0, r.1) {
                Ok((_, bbox)) => self.workers.dispatch(
                    w,
                    tiles::Job {
                        rx: r.0,
                        rz: r.1,
                        bbox,
                    },
                ),
                Err(_) => {
                    self.blocked.push(r);
                    self.write_host();
                }
            }
        }
        if let Some(done) = self.workers.wait_recv(wait) {
            self.publish(done);
        }
    }

    fn publish(&mut self, done: tiles::Done) {
        let r = (done.rx, done.rz);
        let result = done.result.and_then(|staged| self.place(r, staged));
        self.workers.release(done.worker);
        match result {
            Ok(()) => {
                self.failures.remove(&r);
                self.ready.insert(r);
                println!("[live] Region {},{} ready ({:.1}s)", r.0, r.1, done.secs);
            }
            Err(e) => {
                let tries = self.failures.get(&r).map_or(0, |f| f.0) + 1;
                eprintln!("[live] Region {},{} failed (try {tries}): {e}", r.0, r.1);
                let wait = if tries >= MAX_TILE_TRIES {
                    self.error = Some(format!("Some land could not be generated: {e}"));
                    RETRY_AFTER_FAILURE
                } else {
                    Duration::from_secs(5 * 4u64.pow(tries - 1))
                };
                self.failures.insert(r, (tries, Instant::now() + wait));
            }
        }
    }

    fn place(&mut self, r: (i32, i32), staged: tiles::Staged) -> Result<(), String> {
        let layout = WorldLayout::of(&self.world_dir);
        let maps_dir = layout.maps_dir(&self.world_dir);
        fs::create_dir_all(&maps_dir).map_err(|e| e.to_string())?;
        for (id, src) in &staged.maps {
            let dst = maps_dir.join(crate::map_item::map_file_name(layout, *id));
            if !region::link_no_replace(src, &dst).map_err(|e| e.to_string())? {
                let _ = fs::remove_file(src);
            }
        }
        let tile = self
            .dir
            .join("tiles")
            .join(format!("r.{}.{}.alt", r.0, r.1));
        tile_pack::write(&staged.region, r.0, r.1, &tile)?;
        let _ = fs::remove_file(&staged.region);
        match crate::go::merge(&self.world_dir, staged.places, self.infinite) {
            Ok(grew) => self.new_places |= grew,
            Err(e) => eprintln!("Warning: the list of places did not take this land: {e}"),
        }
        let (rect, ll) = tiles::region_bbox(&self.proj, r.0, r.1)?;
        crate::one_world::record_live_tile(&self.world_dir, &ll, &rect, staged.preview.as_deref())
    }

    fn gave_up(&self, r: (i32, i32)) -> bool {
        self.blocked.contains(&r) || self.failures.get(&r).is_some_and(|f| f.0 >= MAX_TILE_TRIES)
    }

    pub(super) fn running(&self) -> usize {
        self.workers.running()
    }

    pub(super) fn stop(&self) {
        self.workers.kill_all();
    }
}

/// Builds the land around the spawn before anything can ask for it.
fn start_area(host: &mut Handover, view: i32, reporter: &Reporter) -> Result<(), String> {
    let (x, z) = (f64::from(host.spawn.0), f64::from(host.spawn.1));
    let needed: Vec<(i32, i32)> = regions_around(x, z, view + 4 + START_ROOM).collect();
    let mut shown = usize::MAX;
    loop {
        if reporter.controls.stopping() {
            return Err("Cancelled".to_string());
        }
        let done = needed.iter().filter(|r| host.ready.contains(r)).count();
        if done != shown {
            shown = done;
            let total = needed.len();
            reporter.say(
                "start_area",
                format!("Generating the land around your start: {done} of {total} areas"),
                Some(done as f64 / total as f64),
            );
            reporter.update(|s| {
                s.step = Some((done as u32, total as u32));
                s.ready = host.ready.iter().copied().collect();
                s.building = host.workers.busy_regions();
            });
        }
        if done == needed.len() {
            return Ok(());
        }
        if needed.iter().any(|&r| host.gave_up(r)) {
            return Err(host.error.clone().unwrap_or_else(|| {
                "The land around the start could not be generated.".to_string()
            }));
        }
        host.tick(&needed, Duration::from_millis(200));
    }
}

/// The server's jar and Java, downloading only with the user's word.
fn provision_server(cfg: &Config, reporter: &Reporter) -> Result<Provisioned, String> {
    let dir = flavor::server_dir(cfg.server);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (build, here) = flavor::available(cfg.server, &dir, cfg.version.as_deref())?;
    if !here && !cfg.allow_download {
        return Err(format!(
            "{} is not downloaded yet ({:.0} MB from the {} project). Allow the download to continue.",
            build.file,
            build.size as f64 / 1e6,
            cfg.server.name()
        ));
    }
    reporter.update(|s| s.version = Some(build.version.clone()));
    let report =
        |what: &str, label: &str, f: Option<f64>| report_download(reporter, what, label, f);
    let jar = flavor::fetch(&dir, &build, &|label, f| report("server", label, f))?;
    let shared = server::server_dir();
    let manifest = mojang::Manifest::load(&shared)?;
    let world_dir = cfg.saves_dir.join(&cfg.world_name);
    if let Some(w) =
        world_game_version(&world_dir).filter(|w| older_than(&manifest, &build.version, w))
    {
        return Err(format!(
            "This world was last opened in Minecraft {w}, and Minecraft {} cannot load it. Choose {w} or newer.",
            build.version
        ));
    }
    let info = manifest.version_info(&build.version, &shared)?;
    let java = java_for(cfg, &info, &build.version, reporter)?;
    reporter.update(|s| s.download = None);
    Ok(Provisioned {
        java,
        jar,
        version: build.version,
    })
}

/// A whole session with a Paper or Leaf server, or beside a server of the user's own.
pub(super) fn run(
    cfg: &Config,
    args: &Args,
    world_dir: &Path,
    start_xz: Option<(f64, f64)>,
    reporter: &Reporter,
) -> Result<(), String> {
    let controls = &*reporter.controls;
    let manifest =
        crate::one_world::Manifest::load(world_dir)?.ok_or("The One World manifest is missing")?;
    let spawn = start_xz
        .map(|(x, z)| (x.floor() as i32, z.floor() as i32))
        .or_else(|| crate::map_item::read_spawn_xz(world_dir))
        .unwrap_or((0, 0));
    let external = cfg.server == ServerKind::External;
    let dir = flavor::server_dir(cfg.server);
    // Asked before anything is downloaded or built.
    if !external && !server::eula_accepted(&server::server_dir()) {
        return Err("Agree to the Minecraft EULA to run the live server.".to_string());
    }

    let next_map = crate::map_item::next_map_id(&WorldLayout::of(world_dir).maps_dir(world_dir));
    let workers = tiles::Workers::new(
        world_dir,
        tile_workers(
            crate::phone::cap(std::thread::available_parallelism().map_or(4, |n| n.get())),
            available_mb(),
        ),
        tiles::tile_flags(args, &manifest),
        tiles::tile_env(args),
        next_map,
    )?;
    let mut host = Handover::new(world_dir, manifest.projection(), workers, spawn)?;
    let view = cfg.view_distance.clamp(4, 32);
    host.infinite = args.infinite_city;

    let result = (|| {
        start_area(&mut host, view as i32, reporter)?;
        if external {
            reporter.update(|s| s.phase = "running".to_string());
            reporter.say(
                "running",
                format!(
                    "Building the land. Start your server with the Arnis Live plugin, folder {}.",
                    host.folder().display()
                ),
                None,
            );
            return session(&mut host, None, None, reporter);
        }
        let provisioned = provision_server(cfg, reporter)?;
        if controls.stopping() {
            return Err("Cancelled".to_string());
        }
        // The app's own server folder, with the agreement the user gave for live servers.
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        if !server::eula_accepted(&dir) {
            server::accept_eula(&dir)?;
        }
        flavor::prepare(
            cfg.server,
            &dir,
            &cfg.world_name,
            host.folder(),
            args.region_format == crate::output_args::RegionFormat::Blinear,
            args.blinear_level,
        )?;
        let preferred = cfg.port.or(Some(lan::DEFAULT_PORT));
        let mut lan = cfg.lan.then(|| lan::Lan::bind(preferred)).transpose()?;
        let port = server::free_port(if lan.is_some() { None } else { preferred });
        let address = lan::address("localhost", lan.as_ref().map_or(port, lan::Lan::port));
        if let Some(game) = mojang::game_dir(&cfg.saves_dir) {
            if let Err(e) = servers_dat::ensure_entry(&game, &address) {
                eprintln!("[live] Could not add the server to the multiplayer list: {e}");
            }
        }
        reporter.say(
            "server_starting",
            format!(
                "Starting the {} {} server (its first start fetches Minecraft's own files)",
                cfg.server.name(),
                provisioned.version
            ),
            None,
        );
        let (rules, cheats) = world_rules(world_dir);
        let saved_ops = Ops::load(world_dir);
        let launch = server::Launch {
            java: &provisioned.java,
            jar: &provisioned.jar,
            saves_dir: &cfg.saves_dir,
            world_name: &cfg.world_name,
            port,
            rcon_port: 0,
            rcon_password: "",
            view_distance: view,
            rules: &rules,
            ops: if cheats { &saved_ops } else { "[]" },
        };
        let mut srv = server::Server::start(&dir, &launch)?;
        // So a later Arnis can stop it, should this one be killed.
        leftover::record(world_dir, srv.pid(), cfg.server.name())?;
        srv.wait_ready(Duration::from_secs(900), &|| controls.stopping())?;
        if let Some(lan) = lan.as_mut() {
            let r = reporter.clone();
            lan.open(port, &server::motd(&cfg.world_name), move |at| {
                r.update(|s| s.lan_address = at);
            })?;
            reporter.update(|s| s.lan = true);
        }
        reporter.update(|s| {
            s.phase = "running".to_string();
            s.address = Some(address.clone());
        });
        reporter.say(
            "running",
            format!(
                "Ready! In Minecraft, open Multiplayer and join \"{}\" ({address}).",
                servers_dat::ENTRY_NAME
            ),
            None,
        );
        let mut ops = Ops::watch(world_dir, &dir, &saved_ops);
        let ran = session(&mut host, Some(&mut srv), Some((&dir, &mut ops)), reporter);
        reporter.say("stopping", "Stopping the server and saving the world", None);
        srv.stop(None, Duration::from_secs(120));
        leftover::forget(world_dir);
        if cheats {
            ops.flush();
        }
        ran
    })();
    host.stop();
    result
}

/// Until stopped, or until the server is.
fn session(
    host: &mut Handover,
    mut srv: Option<&mut server::Server>,
    mut ops: Option<(&Path, &mut Ops)>,
    reporter: &Reporter,
) -> Result<(), String> {
    let controls = &*reporter.controls;
    let heads: Arc<Mutex<HashMap<String, Option<String>>>> = Arc::default();
    let jumps = AtomicU64::new(0);
    let mut teleport: Option<(f64, f64)> = None;
    let mut last_status = Instant::now();
    while !controls.stopping() {
        if let Some(srv) = srv.as_deref_mut() {
            if !srv.running() {
                let tail = srv.tail(60);
                if tail.contains("Stopping server") && !tail.contains("unexpected exception") {
                    return Ok(());
                }
                return Err(format!("The server stopped. Last lines:\n{}", srv.tail(12)));
            }
            let actions =
                std::mem::take(&mut *controls.players.lock().unwrap_or_else(|e| e.into_inner()));
            let lines =
                std::mem::take(&mut *controls.console.lock().unwrap_or_else(|e| e.into_inner()));
            for line in lines {
                srv.command(&line);
            }
            for (name, action) in actions {
                if valid_name(&name) {
                    let word = match action {
                        PlayerAction::Op => "op",
                        PlayerAction::Deop => "deop",
                        PlayerAction::Kick => "kick",
                        PlayerAction::Ban => "ban",
                        PlayerAction::Unban => "pardon",
                    };
                    srv.command(&format!("{word} {name}"));
                }
            }
        }
        let asked = controls
            .teleport
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some((lat, lon)) = asked {
            teleport = Some((host.proj.x_for_lon(lon), host.proj.z_for_lat(lat)));
            reporter.update(|s| {
                s.teleport_pending = true;
                s.teleport_failed = false;
            });
        }
        let mut first = Vec::new();
        if let Some((x, z)) = teleport {
            first = regions_around(x, z, 16).collect();
            if first.iter().all(|r| host.ready.contains(r)) {
                host.jump(jumps.fetch_add(1, Ordering::Relaxed) + 1, x, z);
                teleport = None;
                reporter.update(|s| s.teleport_pending = false);
            } else if first.iter().any(|&r| host.gave_up(r)) {
                teleport = None;
                reporter.update(|s| {
                    s.teleport_pending = false;
                    s.teleport_failed = true;
                });
            }
        }
        host.tick(&first, Duration::from_millis(100));
        std::thread::sleep(POLL);
        if let Some((_, ops)) = ops.as_mut() {
            ops.keep();
        }
        if last_status.elapsed() < Duration::from_millis(500) {
            continue;
        }
        last_status = Instant::now();
        for name in host.players.keys() {
            let mut known = heads.lock().unwrap_or_else(|e| e.into_inner());
            if !known.contains_key(name) && valid_name(name) {
                known.insert(name.clone(), None);
                let (heads, name) = (heads.clone(), name.clone());
                std::thread::spawn(move || {
                    let head = mojang::player_head(&name);
                    heads
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .insert(name, head);
                });
            }
        }
        let server_list = |file: &str| {
            ops.as_ref()
                .map_or_else(Vec::new, |(dir, _)| listed_names(&dir.join(file)))
        };
        let (opped, banned) = (server_list("ops.json"), server_list("banned-players.json"));
        let known = heads.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut spots: Vec<PlayerSpot> = host
            .players
            .iter()
            .map(|(name, p)| PlayerSpot {
                name: name.clone(),
                lat: Some(host.proj.lat_for_z(p.z)),
                lon: Some(host.proj.lon_for_x(p.x)),
                x: Some(p.x),
                z: Some(p.z),
                head: known.get(name).cloned().flatten(),
                op: opped.iter().any(|o| o.eq_ignore_ascii_case(name)),
                here: None,
            })
            .collect();
        spots.sort_by(|a, b| a.name.cmp(&b.name));
        reporter.update(|s| {
            s.players = spots;
            s.banned = banned;
            s.ready = host.ready.iter().copied().collect();
            s.building = host.workers.busy_regions();
            s.tiles_done = host.ready.len() as u32;
            s.tiles_running = host.running() as u32;
            s.tiles_failed = host.failures.len() as u32;
            s.error = host.error.clone();
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_and_saved_tiles_count_as_built() {
        let dir = tempfile::tempdir().unwrap();
        for f in ["r.0.0.alt", "r.-3.2.done", "r.1.1.tmp", "state.json"] {
            fs::write(dir.path().join(f), "").unwrap();
        }
        let got = tiles_on_disk(dir.path());
        assert_eq!(got, HashSet::from([(0, 0), (-3, 2)]));
    }
}
