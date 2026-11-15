#[derive(Clone, Copy, Debug)]
pub enum AppEvent {
    Show,
    Quit,
    SetSound(bool),
    SetAutostart(bool),
    SetHideFullscreen(bool),
    ResetPosition,
    OpenSettings,
    Fullscreen(bool),
}
