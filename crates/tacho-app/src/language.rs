//! 화면 문구와 언어 선택.

use objc2_foundation::NSLocale;

/// 메뉴에서 고르는 값. 기본은 시스템 언어와 관계없이 영어다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Korean,
    System,
}

pub struct Text {
    pub memory: &'static str,
    pub show_widget: &'static str,
    pub widget_layout: &'static str,
    /// `WidgetLayout::ALL` 순서.
    pub layouts: [&'static str; 3],
    pub always_on_top: &'static str,
    pub launch_at_login: &'static str,
    pub language: &'static str,
    /// `Language::ALL` 순서.
    pub languages: [&'static str; 3],
    pub quit: &'static str,
    pub login_failed: &'static str,
    pub login_needs_approval: &'static str,
    pub ok: &'static str,
}

static ENGLISH: Text = Text {
    memory: "Memory",
    show_widget: "Show Widget",
    widget_layout: "Widget Layout",
    layouts: ["Instrument Cluster", "Triple Gauges", "Numbers and Graph"],
    always_on_top: "Always on Top",
    launch_at_login: "Launch at Login",
    language: "Language",
    languages: ["English", "한국어", "Match System"],
    quit: "Quit TachoMac",
    login_failed: "Couldn’t Change Launch at Login",
    login_needs_approval: "Allow TachoMac in System Settings > General > Login Items.",
    ok: "OK",
};

static KOREAN: Text = Text {
    memory: "메모리",
    show_widget: "위젯 보이기",
    widget_layout: "위젯 모양",
    layouts: ["자동차 계기판", "3연 계기", "숫자와 추이 그래프"],
    always_on_top: "항상 위에 표시",
    launch_at_login: "로그인 시 자동 실행",
    language: "언어(Language)",
    languages: ["English", "한국어", "시스템 언어 따르기"],
    quit: "TachoMac 종료",
    login_failed: "로그인 시 자동 실행을 변경하지 못했습니다",
    login_needs_approval: "시스템 설정 > 일반 > 로그인 항목에서 TachoMac을 허용해 주세요.",
    ok: "확인",
};

impl Language {
    /// 순서가 저장 값과 메뉴 태그가 되므로 바꾸지 않는다.
    pub const ALL: [Self; 3] = [Self::English, Self::Korean, Self::System];

    /// 알 수 없는 값이면 영어를 쓴다.
    pub fn from_index(index: isize) -> Self {
        usize::try_from(index)
            .ok()
            .and_then(|i| Self::ALL.get(i).copied())
            .unwrap_or_default()
    }

    pub fn index(self) -> isize {
        self as isize
    }

    pub fn text(self) -> &'static Text {
        match self {
            Self::English => &ENGLISH,
            Self::Korean => &KOREAN,
            Self::System => {
                let preferred = NSLocale::preferredLanguages().firstObject();
                text_for_locale(&preferred.map(|l| l.to_string()).unwrap_or_default())
            }
        }
    }
}

/// 지원하지 않는 언어는 영어로 보여준다.
fn text_for_locale(locale: &str) -> &'static Text {
    match locale.split(['-', '_']).next() {
        Some("ko") => &KOREAN,
        _ => &ENGLISH,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_the_default() {
        assert_eq!(Language::from_index(0), Language::English);
        assert_eq!(Language::from_index(-1), Language::English);
        assert_eq!(Language::from_index(99), Language::English);
        assert_eq!(Language::English.text().quit, "Quit TachoMac");
    }

    #[test]
    fn index_round_trips() {
        for language in Language::ALL {
            assert_eq!(Language::from_index(language.index()), language);
        }
    }

    #[test]
    fn system_locale_picks_korean_or_falls_back_to_english() {
        for locale in ["ko", "ko-KR", "ko_KR"] {
            assert_eq!(text_for_locale(locale).ok, "확인", "{locale}");
        }
        for locale in ["en-US", "ja-JP", "kok-IN", ""] {
            assert_eq!(text_for_locale(locale).ok, "OK", "{locale}");
        }
    }
}
