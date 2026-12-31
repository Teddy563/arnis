//! One column of blocks, as the parts of Arnis Infinite that stand on top of the generated
//! houses describe it: overpasses, footbridges, water, open land, glitch districts. The
//! world places the column, the map shows its top, so the two cannot differ. Pure.

/// The materials a column is made of; `infinite_city_odd` turns them into blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mat {
    Air,
    Road,
    RoadLine,
    Stone,
    StoneBrick,
    Smooth,
    /// A wall or fence running along x or along z, and a lone fence post.
    RailX,
    RailZ,
    FenceX,
    FenceZ,
    Fence,
    Lantern,
    HangingLantern,
    Planks,
    Glass,
    Roof,
    RoofSlab,
    /// A half block, lower half: stone bricks.
    Slab,
    /// Stairs that climb towards +x, -x, +z, -z.
    StairE,
    StairW,
    StairS,
    #[allow(dead_code)] // completes the four directions; matched where stairs are written
    StairN,
    Skylight,
    Brick,
    Iron,
    Water,
    White,
    OakPlanks,
    Bedrock,
    Bookshelf,
    Barrel,
    Bed,
    Carpet,
    Pot,
    TopSlab,
    StairTop,
    /// A door facing south, shut or standing open.
    DoorLower,
    DoorUpper,
    DoorOpenLower,
    DoorOpenUpper,
    Grass,
    Dirt,
    DirtPath,
    Sand,
    Gravel,
    OakLog,
    BirchLog,
    SpruceLog,
    DarkLog,
    OakLeaves,
    BirchLeaves,
    SpruceLeaves,
    DarkLeaves,
    Poppy,
    Daisy,
    Farmland,
    Wheat,
    Carrots,
    TrackX,
    Prismarine,
    Quartz,
    Blue,
    LightBlue,
    Green,
    Red,
    SeaLantern,
    Bench,
    WhiteClay,
    DarkStairE,
    DarkStairW,
    SpruceDoorLower,
    SpruceDoorUpper,
    Pane,
    Andesite,
    GrayGlass,
    LightGray,
    Moss,
    SmoothSand,
    CutSand,
    Clay,
    GrayClay,
    OrangeClay,
    BlackGlass,
    DarkGray,
    RedClay,
    Granite,
    BlueClay,
    WhiteConcrete,
    WalkStone,
    WalkConcrete,
    BarsX,
    BarsZ,
    /// A fence that joins its neighbours, whichever way they lie: bridge and quay railings.
    Railing,
    /// Planks that only fill what is empty: the inner edge of a walkway, where a house is set back.
    Ledge,
}

#[derive(Clone, Copy, Debug)]
pub struct Op {
    pub y0: i32,
    pub y1: i32,
    pub mat: Mat,
    /// Only where something already stands: openings and linings in houses.
    pub solid_only: bool,
}

/// What one part adds to the column at a cell.
#[derive(Default)]
pub struct Column {
    pub ops: Vec<Op>,
}

impl Column {
    pub fn set(&mut self, mat: Mat, y0: i32, y1: i32) {
        self.ops.push(Op {
            y0,
            y1,
            mat,
            solid_only: false,
        });
    }
    pub fn at(&mut self, mat: Mat, y: i32) {
        self.set(mat, y, y);
    }
    pub fn over_solid(&mut self, mat: Mat, y0: i32, y1: i32) {
        self.ops.push(Op {
            y0,
            y1,
            mat,
            solid_only: true,
        });
    }
}
