//! Widget layout chosen by the user.

use objc2_foundation::NSSize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WidgetLayout {
    #[default]
    Cluster,
    Triple,
    History,
}

impl WidgetLayout {
    /// The order doubles as the stored value and menu tag, so do not reorder.
    pub const ALL: [Self; 3] = [Self::Cluster, Self::Triple, Self::History];

    /// Falls back to the default layout for unknown values.
    pub fn from_index(index: isize) -> Self {
        usize::try_from(index)
            .ok()
            .and_then(|i| Self::ALL.get(i).copied())
            .unwrap_or_default()
    }

    pub fn index(self) -> isize {
        self as isize
    }

    pub fn size(self) -> NSSize {
        match self {
            Self::Cluster => NSSize::new(360.0, 236.0),
            Self::Triple => NSSize::new(420.0, 148.0),
            Self::History => NSSize::new(330.0, 260.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_round_trips() {
        for layout in WidgetLayout::ALL {
            assert_eq!(WidgetLayout::from_index(layout.index()), layout);
        }
    }

    #[test]
    fn unknown_index_falls_back_to_default() {
        assert_eq!(WidgetLayout::from_index(-1), WidgetLayout::Cluster);
        assert_eq!(WidgetLayout::from_index(99), WidgetLayout::Cluster);
    }
}
