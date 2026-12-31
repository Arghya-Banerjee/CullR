//! Application actions independent of the UI toolkit.

use crate::{ColorLabel, Rating};

/// A command produced by a keyboard or UI control.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Action {
    /// Next photo.
    NextPhoto,
    /// Previous photo.
    PrevPhoto,
    /// Move up a grid row or swap compare panes.
    GridUp,
    /// Move down a grid row.
    GridDown,
    /// Pick the photo.
    Pick,
    /// Reject the photo.
    Reject,
    /// Clear the flag.
    Unflag,
    /// Open Loupe.
    ViewLoupe,
    /// Open Grid.
    ViewGrid,
    /// Open Compare.
    ViewCompare,
    /// Open Survey or return to the current shortlist.
    ViewSurvey,
    /// Remove the focused photo from the Survey shortlist.
    SurveyRemove,
    /// Restore the last photo removed from the Survey shortlist.
    SurveyRestore,
    /// Toggle fit and actual size.
    ToggleZoom,
    /// Grow thumbnails.
    GrowThumbnails,
    /// Shrink thumbnails.
    ShrinkThumbnails,
    /// Toggle focus mode.
    ToggleFocusMode,
    /// Toggle the EXIF overlay.
    ToggleExifOverlay,
    /// Open a folder.
    OpenFolder,
    /// Undo an edit.
    Undo,
    /// Redo an edit.
    Redo,
    /// Open the safe-delete dialog.
    Delete,
    /// Show shortcut help.
    ShowShortcutHelp,
    /// Select all visible photos.
    SelectAll,
    /// Focus search.
    FocusSearch,
    /// Toggle auto-advance.
    ToggleAutoAdvance,
    /// Open the selected photo.
    OpenSelected,
    /// Clear focus or close an overlay.
    Escape,
    /// Toggle the performance overlay.
    TogglePerformanceOverlay,
    /// Set a validated number of stars.
    SetRating(Rating),
    /// Toggle a standard color.
    ToggleLabel(ColorLabel),
}

impl Action {
    /// The key used for this action in the config file.
    pub const fn config_name(self) -> &'static str {
        match self {
            Self::NextPhoto => "next_photo",
            Self::PrevPhoto => "prev_photo",
            Self::GridUp => "grid_up",
            Self::GridDown => "grid_down",
            Self::Pick => "pick",
            Self::Reject => "reject",
            Self::Unflag => "unflag",
            Self::ViewLoupe => "view_loupe",
            Self::ViewGrid => "view_grid",
            Self::ViewCompare => "view_compare",
            Self::ViewSurvey => "view_survey",
            Self::SurveyRemove => "survey_remove",
            Self::SurveyRestore => "survey_restore",
            Self::ToggleZoom => "toggle_zoom",
            Self::GrowThumbnails => "grow_thumbnails",
            Self::ShrinkThumbnails => "shrink_thumbnails",
            Self::ToggleFocusMode => "toggle_focus_mode",
            Self::ToggleExifOverlay => "toggle_exif_overlay",
            Self::OpenFolder => "open_folder",
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::Delete => "delete",
            Self::ShowShortcutHelp => "show_shortcut_help",
            Self::SelectAll => "select_all",
            Self::FocusSearch => "focus_search",
            Self::ToggleAutoAdvance => "toggle_auto_advance",
            Self::OpenSelected => "open_selected",
            Self::Escape => "escape",
            Self::TogglePerformanceOverlay => "toggle_performance_overlay",
            Self::SetRating(rating) => [
                "rating_0", "rating_1", "rating_2", "rating_3", "rating_4", "rating_5",
            ][rating.stars() as usize],
            Self::ToggleLabel(color) => match color {
                ColorLabel::Red => "label_red",
                ColorLabel::Yellow => "label_yellow",
                ColorLabel::Green => "label_green",
                ColorLabel::Blue => "label_blue",
                ColorLabel::Purple => "label_purple",
            },
        }
    }

    /// Finds an action from its config file key.
    pub fn from_config_name(name: &str) -> Option<Self> {
        match name {
            "next_photo" => Some(Self::NextPhoto),
            "prev_photo" => Some(Self::PrevPhoto),
            "grid_up" => Some(Self::GridUp),
            "grid_down" => Some(Self::GridDown),
            "pick" => Some(Self::Pick),
            "reject" => Some(Self::Reject),
            "unflag" => Some(Self::Unflag),
            "view_loupe" => Some(Self::ViewLoupe),
            "view_grid" => Some(Self::ViewGrid),
            "view_compare" => Some(Self::ViewCompare),
            "view_survey" => Some(Self::ViewSurvey),
            "survey_remove" => Some(Self::SurveyRemove),
            "survey_restore" => Some(Self::SurveyRestore),
            "toggle_zoom" => Some(Self::ToggleZoom),
            "grow_thumbnails" => Some(Self::GrowThumbnails),
            "shrink_thumbnails" => Some(Self::ShrinkThumbnails),
            "toggle_focus_mode" => Some(Self::ToggleFocusMode),
            "toggle_exif_overlay" => Some(Self::ToggleExifOverlay),
            "open_folder" => Some(Self::OpenFolder),
            "undo" => Some(Self::Undo),
            "redo" => Some(Self::Redo),
            "delete" => Some(Self::Delete),
            "show_shortcut_help" => Some(Self::ShowShortcutHelp),
            "select_all" => Some(Self::SelectAll),
            "focus_search" => Some(Self::FocusSearch),
            "toggle_auto_advance" => Some(Self::ToggleAutoAdvance),
            "open_selected" => Some(Self::OpenSelected),
            "escape" => Some(Self::Escape),
            "toggle_performance_overlay" => Some(Self::TogglePerformanceOverlay),
            "label_red" => Some(Self::ToggleLabel(ColorLabel::Red)),
            "label_yellow" => Some(Self::ToggleLabel(ColorLabel::Yellow)),
            "label_green" => Some(Self::ToggleLabel(ColorLabel::Green)),
            "label_blue" => Some(Self::ToggleLabel(ColorLabel::Blue)),
            "label_purple" => Some(Self::ToggleLabel(ColorLabel::Purple)),
            _ => {
                let stars: u8 = name.strip_prefix("rating_")?.parse().ok()?;
                Rating::try_from(stars).ok().map(Self::SetRating)
            }
        }
    }
}
