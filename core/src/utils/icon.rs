//! The icons that come with Yoru, drawn as text in a font of their own.
//!
//! They are a part of Lucide 1.96.0, see `assets/icons/LICENSE`, under the codes they have in its own
//! font. `icons.ttf` holds only the ones listed below, each scaled by `Icon::SCALE` and centered on
//! the middle of a capital letter, 0.36 of the font size above the baseline.

use crate::utils::Font;

macro_rules! icons {
    ($($name:ident = $code:literal,)*) => {
        /// An icon, named as on [lucide.dev](https://lucide.dev/icons). It is drawn as text, so it
        /// has a text's color and stays sharp at any size and scale. Behind the default `icons`
        /// feature.
        ///
        /// Show one with `Text::icon`, in a line of text with `Span::icon`, or on a button with
        /// `Button::icon`.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[repr(u16)]
        pub enum Icon {
            $($name = $code,)*
        }

        impl Icon {
            pub const ALL: &[Self] = &[$(Self::$name,)*];
        }
    };
}

icons! {
    // Actions
    Plus = 0xE13D,
    Minus = 0xE11C,
    X = 0xE1B2,
    Check = 0xE06C,
    Search = 0xE151,
    Settings = 0xE154,
    SlidersHorizontal = 0xE29A,
    Funnel = 0xE0DC,
    Ellipsis = 0xE0B6,
    EllipsisVertical = 0xE0B7,
    Menu = 0xE115,
    GripVertical = 0xE0EB,
    Pencil = 0xE1F9,
    Trash2 = 0xE18E,
    Copy = 0xE09E,
    Clipboard = 0xE085,
    Scissors = 0xE14E,
    Save = 0xE14D,
    Undo = 0xE19B,
    Redo = 0xE143,
    RefreshCw = 0xE145,
    RotateCcw = 0xE148,
    Download = 0xE0B2,
    Upload = 0xE19E,
    Share2 = 0xE156,
    Send = 0xE152,
    Printer = 0xE141,
    Link = 0xE102,
    Unlink = 0xE19C,
    ExternalLink = 0xE0B9,
    LogIn = 0xE10D,
    LogOut = 0xE10E,
    Power = 0xE140,
    Maximize = 0xE112,
    Minimize = 0xE11A,
    ZoomIn = 0xE1B6,
    ZoomOut = 0xE1B7,
    Move = 0xE121,
    // Arrows
    ArrowUp = 0xE04A,
    ArrowDown = 0xE042,
    ArrowLeft = 0xE048,
    ArrowRight = 0xE049,
    ArrowUpDown = 0xE37D,
    ChevronUp = 0xE070,
    ChevronDown = 0xE06D,
    ChevronLeft = 0xE06E,
    ChevronRight = 0xE06F,
    ChevronsUpDown = 0xE211,
    ChevronsLeft = 0xE072,
    ChevronsRight = 0xE073,
    CornerDownLeft = 0xE0A1,
    // Status
    Info = 0xE0F9,
    CircleAlert = 0xE077,
    CircleCheck = 0xE226,
    CircleQuestionMark = 0xE082,
    CircleX = 0xE084,
    TriangleAlert = 0xE193,
    Ban = 0xE051,
    LoaderCircle = 0xE10A,
    Clock = 0xE087,
    Bell = 0xE059,
    BellOff = 0xE05A,
    Eye = 0xE0BA,
    EyeOff = 0xE0BB,
    Lock = 0xE10B,
    LockOpen = 0xE10C,
    Shield = 0xE158,
    Star = 0xE176,
    Heart = 0xE0F2,
    Bookmark = 0xE060,
    Flag = 0xE0D1,
    Pin = 0xE259,
    ThumbsUp = 0xE18A,
    ThumbsDown = 0xE189,
    Zap = 0xE1B4,
    // Files and data
    File = 0xE0C0,
    FileText = 0xE0CC,
    FilePlus = 0xE0C9,
    Folder = 0xE0D7,
    FolderOpen = 0xE247,
    FolderPlus = 0xE0D9,
    Archive = 0xE041,
    Database = 0xE0AD,
    Server = 0xE153,
    Cloud = 0xE088,
    HardDrive = 0xE0ED,
    Package = 0xE129,
    Inbox = 0xE0F7,
    History = 0xE1F5,
    Table = 0xE17D,
    List = 0xE106,
    ListOrdered = 0xE1D1,
    ListChecks = 0xE1D0,
    LayoutGrid = 0xE0FF,
    LayoutDashboard = 0xE1C1,
    Columns2 = 0xE098,
    PanelLeft = 0xE12A,
    PanelRight = 0xE431,
    Layers = 0xE529,
    ChartLine = 0xE2A5,
    ChartColumn = 0xE2A3,
    ChartPie = 0xE06B,
    // Media
    Play = 0xE13C,
    Pause = 0xE12E,
    Square = 0xE167,
    SkipBack = 0xE15F,
    SkipForward = 0xE160,
    Repeat = 0xE146,
    Shuffle = 0xE15E,
    Volume = 0xE1A9,
    Volume2 = 0xE1AB,
    VolumeX = 0xE1AC,
    Mic = 0xE118,
    MicOff = 0xE119,
    Music = 0xE122,
    Video = 0xE1A5,
    Camera = 0xE064,
    Image = 0xE0F6,
    Film = 0xE0D0,
    Headphones = 0xE0F1,
    // People and places
    User = 0xE19F,
    Users = 0xE1A4,
    UserPlus = 0xE1A2,
    Mail = 0xE10F,
    Phone = 0xE133,
    MessageSquare = 0xE117,
    AtSign = 0xE04E,
    Calendar = 0xE063,
    House = 0xE0F5,
    Building = 0xE1CC,
    Map = 0xE110,
    MapPin = 0xE111,
    Globe = 0xE0E8,
    Tag = 0xE17F,
    ShoppingCart = 0xE15C,
    CreditCard = 0xE0AA,
    Gift = 0xE0E1,
    // Devices and tools
    Monitor = 0xE11D,
    Laptop = 0xE1CD,
    Smartphone = 0xE163,
    Keyboard = 0xE284,
    Mouse = 0xE28E,
    Cpu = 0xE0A9,
    Wifi = 0xE1AE,
    WifiOff = 0xE1AF,
    Bluetooth = 0xE05C,
    Battery = 0xE053,
    Plug = 0xE37F,
    Terminal = 0xE181,
    Code = 0xE093,
    Bug = 0xE20C,
    GitBranch = 0xE0E2,
    Wrench = 0xE1B1,
    Key = 0xE0FD,
    Palette = 0xE1DD,
    Pipette = 0xE13B,
    Brush = 0xE1D3,
    Type = 0xE198,
    Bold = 0xE05D,
    Italic = 0xE0FB,
    Underline = 0xE19A,
    AlignLeft = 0xE185,
    AlignCenter = 0xE182,
    AlignRight = 0xE183,
    Hash = 0xE0EF,
    // Weather
    Sun = 0xE178,
    Moon = 0xE11E,
    CloudRain = 0xE08E,
    Snowflake = 0xE165,
    Thermometer = 0xE186,
}

impl Icon {
    /// The font's file.
    pub(crate) const FILE: &'static [u8] = include_bytes!("../../assets/icons/icons.ttf");

    /// How much bigger than the font size an icon is drawn, which makes it fit the text around it.
    pub const SCALE: f32 = 1.25;

    /// The font the icons are in.
    pub fn font() -> Font {
        Font::named("Yoru Icons")
    }

    /// The character it has in that font.
    pub fn char(self) -> char {
        // every code is in the private use area, which has no surrogates
        char::from_u32(self as u32).unwrap_or(char::REPLACEMENT_CHARACTER)
    }

    pub fn from_char(c: char) -> Option<Self> {
        Self::ALL.iter().copied().find(|icon| icon.char() == c)
    }
}
