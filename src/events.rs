#[derive(Clone, Copy, Debug)]
pub enum AppEvent {
    Show,
    Quit,
    SetSound(bool),
    SetAutostart(bool),
    SetHideFullscreen(bool),
    ResetPosition,
    OpenSettings,
    /// The tray's "Open Tamatisi": the window back in Window mode (S4).
    OpenWindow,
    /// The tray's "Settings…": the window in Window mode on the Settings screen
    /// (S4).
    OpenSettingsScreen,
    Fullscreen(bool),
    /// Usable height of the window's monitor, logical px (P15).
    WorkArea(u16),
    /// A focus block reached 0:00 and was appended to the history file.
    BlockFinished(crate::history::BlockRecord),
    /// The pointer was pressed outside the pill and its menu while the menu was
    /// open (x11 thread; clicks outside the window never reach egui).
    DismissPillMenu,
}
