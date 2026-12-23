//! 사용자가 고르는 위젯 모양.

use objc2_foundation::NSSize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WidgetLayout {
    #[default]
    Cluster,
    Triple,
    History,
}

impl WidgetLayout {
    /// 순서가 저장 값과 메뉴 태그가 되므로 바꾸지 않는다.
    pub const ALL: [Self; 3] = [Self::Cluster, Self::Triple, Self::History];

    /// 알 수 없는 값이면 기본 모양을 쓴다.
    pub fn from_index(index: isize) -> Self {
        usize::try_from(index)
            .ok()
            .and_then(|i| Self::ALL.get(i).copied())
            .unwrap_or_default()
    }

    pub fn index(self) -> isize {
        self as isize
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Cluster => "자동차 계기판",
            Self::Triple => "3연 계기",
            Self::History => "숫자와 추이 그래프",
        }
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
