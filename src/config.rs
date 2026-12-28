use eframe::egui::Color32;

// Window and motion
pub const APPLICATION_TITLE: &str = "TuxShell";
pub const RELEASE: &str = env!("CARGO_PKG_VERSION");
pub const INTERFACE_FONT: f32 = 14.0;
pub const STARTING_WIDTH: f32 = 1160.0;
pub const STARTING_HEIGHT: f32 = 740.0;
pub const MINIMUM_WIDTH: f32 = 820.0;
pub const MINIMUM_HEIGHT: f32 = 540.0;
pub const EXPANDED_SIDEBAR: f32 = 212.0;
pub const COLLAPSED_SIDEBAR: f32 = 76.0;
pub const SIDEBAR_TRANSITION: u64 = 175;
pub const PAGE_TRANSITION: u64 = 155;
pub const NOTICE_DURATION: u64 = 7500;
pub const CANVAS: Color32 = Color32::from_rgb(19, 20, 22);
pub const SIDEBAR: Color32 = Color32::from_rgb(27, 28, 31);
pub const SURFACE: Color32 = Color32::from_rgb(31, 32, 35);
pub const BORDER: Color32 = Color32::from_rgb(56, 57, 62);
pub const PRIMARY: Color32 = Color32::from_rgb(191, 53, 36);
pub const PRIMARY_HOVER: Color32 = Color32::from_rgb(204, 61, 35);
pub const PRIMARY_EDGE: Color32 = Color32::from_rgb(245, 101, 70);
pub const SELECTED: Color32 = Color32::from_rgb(72, 38, 33);
pub const FOCUS: Color32 = Color32::from_rgb(255, 128, 100);
pub const FOREGROUND: Color32 = Color32::from_rgb(246, 244, 243);
pub const INTRO_MOVEMENT: u64 = 1360;
pub const INTRO_FADE: u64 = 240;
pub const ILLUSTRATION_WIDTH: f32 = 640.0;
pub const ILLUSTRATION_HEIGHT: f32 = 170.0;
pub const LIGHT_CYCLE: u64 = 4600;
pub const SIDE_INSET: f32 = 34.0;
pub const VERTICAL_INSET: f32 = 30.0;
pub const SEARCH_HEIGHT: f32 = 44.0;
pub const HOST_ROW_HEIGHT: f32 = 94.0;
pub const HOST_ROW_GAP: f32 = 10.0;
pub const AUTHENTICATION_DETAILS_THRESHOLD: f32 = 670.0;
pub const ACTION_HEIGHT: f32 = 38.0;
pub const ICON_BUTTON_SIZE: f32 = 36.0;
pub const TOOLTIP_DELAY: u64 = 550;
pub const DIALOG_WIDTH: f32 = 506.0;
pub const FIELD_SPACING: f32 = 12.0;
pub const PORT_FIELD_WIDTH: f32 = 105.0;
pub const TAB_STRIP_HEIGHT: f32 = 48.0;
pub const STATUS_HEIGHT: f32 = 45.0;
pub const GRID_LABEL_THRESHOLD: f32 = 660.0;
pub const CONNECTION_PULSE: u64 = 1650;

// Shortcuts and host actions
pub const DEFAULT_PORT: usize = 22;
pub const DUPLICATE_SUFFIX: &str = " copy";

// Profile and validation
pub const PROFILE_DATABASE: &str = "hosts.sqlite";
pub const SINGLE_INSTANCE_LOCK: &str = "profile.lock";
pub const ADDRESS_INPUT_LIMIT: usize = 254;
pub const DNS_MAXIMUM_LENGTH: usize = 253;
pub const DNS_LABEL_MAXIMUM: usize = 63;
pub const SQLITE_SCHEMA: usize = 1;
pub const BUSY_TIMEOUT: u64 = 750;
pub const TRUSTED_SCHEMA: bool = false;
pub const INITIAL_MOTION: bool = true;
pub const DISPLAY_NAME_LIMIT: usize = 253;
pub const LOWEST_PORT: usize = 1;
pub const HIGHEST_PORT: usize = 65535;
pub const USERNAME_LIMIT: usize = 128;
pub const PRIVATE_KEY_PATH_LIMIT: usize = 4096;

// SSH and trust
pub const SIGN_IN_DEADLINE: u64 = 300000;
pub const OUTPUT_LIMIT: usize = 1048576;
pub const DNS_DEADLINE: u64 = 15;
pub const TCP_CONNECT_DEADLINE: u64 = 15;
pub const HANDSHAKE_DEADLINE: u64 = 15;
pub const KEY_EXCHANGE: &str = "curve25519-sha256,curve25519-sha256@libssh.org,ecdh-sha2-nistp256,ecdh-sha2-nistp384,ecdh-sha2-nistp521,diffie-hellman-group16-sha512,diffie-hellman-group14-sha256,diffie-hellman-group-exchange-sha256";
pub const SERVER_KEY_ALGORITHMS: &str = "ssh-ed25519,ecdsa-sha2-nistp256,ecdsa-sha2-nistp384,ecdsa-sha2-nistp521,rsa-sha2-512,rsa-sha2-256";
pub const CIPHERS: &str =
    "aes256-gcm@openssh.com,aes128-gcm@openssh.com,aes256-ctr,aes192-ctr,aes128-ctr";
pub const MESSAGE_AUTHENTICATION: &str =
    "hmac-sha2-512-etm@openssh.com,hmac-sha2-256-etm@openssh.com,hmac-sha2-512,hmac-sha2-256";
pub const DIGEST_LENGTH: usize = 32;
pub const ALGORITHM_LABEL_MAXIMUM: usize = 100;
pub const CREDENTIAL_LIMIT: usize = 4096;
pub const KEY_FILE_LIMIT: usize = 1048576;
pub const PTY_TYPE: &str = "xterm-256color";
pub const SSH_CHANNEL_WINDOW: usize = 2097152;
pub const SSH_MAXIMUM_PACKET: usize = 32768;
pub const CHANNEL_OPERATION_DEADLINE: u64 = 15;
pub const KEEPALIVE_INTERVAL: u64 = 30;
pub const WRITE_DEADLINE: u64 = 30;
pub const WRITE_BATCH: usize = 16384;
pub const READ_BATCH: usize = 32768;
pub const INPUT_LIMIT: usize = 262144;
pub const OUTPUT_PER_TURN: usize = 65536;

// Terminal
pub const INITIAL_COLUMNS: usize = 80;
pub const INITIAL_ROWS: usize = 24;
#[cfg(windows)]
pub const TERMINAL_FONT: &str = "Consolas";
pub const INITIAL_FONT_SIZE: f32 = 15.0;
pub const MINIMUM_FONT_SIZE: f32 = 9.0;
pub const MAXIMUM_FONT_SIZE: f32 = 36.0;
pub const ZOOM_INCREMENT: f32 = 1.0;
pub const GRID_MARGIN: f32 = 12.0;
pub const TEXT_COLOR: Color32 = Color32::from_rgb(231, 229, 227);
pub const BACKGROUND_COLOR: Color32 = Color32::from_rgb(19, 20, 22);
pub const SELECTION_COLOR: Color32 = Color32::from_rgb(118, 54, 44);
pub const CURSOR_COLOR: Color32 = Color32::from_rgb(255, 146, 117);
pub const FOCUSED_CURSOR_HEIGHT: f32 = 2.0;
pub const HISTORY_LINE_LIMIT: usize = 4000;
pub const HISTORY_CELL_LIMIT: usize = 300000;
pub const PASTE_LIMIT: usize = 65536;
