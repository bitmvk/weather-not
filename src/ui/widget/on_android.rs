use super::{Kind, Tap};
use crate::barry::Scene;
use crate::ui::app::Locating;
use crate::ui::face::ROUND;
use crate::ui::palette::rgb;
use crate::ui::sky::Look;

const MANIFEST: &str = include_str!("../../../android/AndroidManifest.xml");
const STRINGS: &str = include_str!("../../../android/res/values/strings.xml");
const PROVIDERS: &str = include_str!("../../../android/src/ForecastWidget.kt");
const WIDGETS: &str = include_str!("../../../android/src/Widgets.kt");
const MAIN_ACTIVITY: &str = include_str!("../../../android/src/MainActivity.kt");
const PROVIDER_CLASSES: [&str; 6] =
    ["ForecastWidget", "BarryWidget", "WeekWidget", "HoursWidget", "GraphWidget", "SmallWidget"];

fn name_in_resources(kind: Kind) -> String {
    format!("{kind:?}").to_lowercase()
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let (_, rest) = text.split_once(start).unwrap_or_else(|| panic!("{start} is missing"));
    rest.split_once(end).unwrap_or_else(|| panic!("{end} is missing after {start}")).0
}

#[test]
fn widgets_that_people_placed_are_still_found_after_an_update() {
    assert!(MANIFEST.contains(r#"package="io.github.bitmvk.weathernot""#));
    let receivers = MANIFEST.matches("<receiver").count();
    assert_eq!(receivers, PROVIDER_CLASSES.len());
    for class in PROVIDER_CLASSES {
        assert!(MANIFEST.contains(&format!(r#"android:name=".{class}""#)), "phones remember {class} by this name");
    }
}

#[test]
fn android_lists_every_kind_by_the_same_name() {
    for (kind, class) in Kind::ALL.into_iter().zip(PROVIDER_CLASSES) {
        let id = name_in_resources(kind);
        for (name, words) in [(format!("widget_{id}"), kind.name()), (format!("widget_{id}_about"), kind.about())] {
            assert!(STRINGS.contains(&format!("<string name=\"{name}\">{words}</string>")), "{name}");
        }
        let receiver = between(MANIFEST, &format!(r#"android:name=".{class}""#), "</receiver>");
        assert!(receiver.contains(&format!("@string/widget_{id}\"")), "{class}");
        assert!(receiver.contains(&format!("@xml/{id}_widget\"")), "{class}");
    }
}

#[test]
fn kotlin_has_the_kinds_in_the_same_order() {
    let list = between(PROVIDERS, "val KINDS = listOf(", "\n)");
    let classes: Vec<&str> = list.split_whitespace().map(|line| line.trim_end_matches("::class.java,")).collect();
    assert_eq!(classes, PROVIDER_CLASSES);
    for (i, kind) in Kind::ALL.into_iter().enumerate() {
        assert_eq!(Kind::at_its_place_in_kotlin(i as i32), Ok(kind));
    }
    for nowhere in [-1, Kind::ALL.len() as i32] {
        assert!(Kind::at_its_place_in_kotlin(nowhere).is_err(), "{nowhere}");
    }
}

#[test]
fn only_android_12_and_newer_gets_the_button_that_opens_the_settings() {
    macro_rules! both {
        ($file:literal) => {
            (
                include_str!(concat!("../../../android/res/xml/", $file)),
                include_str!(concat!("../../../android/res/xml-v31/", $file)),
            )
        };
    }
    let files = [
        both!("forecast_widget.xml"),
        both!("barry_widget.xml"),
        both!("week_widget.xml"),
        both!("hours_widget.xml"),
        both!("graph_widget.xml"),
        both!("small_widget.xml"),
    ];
    for (kind, (before, since)) in Kind::ALL.into_iter().zip(files) {
        let id = name_in_resources(kind);
        assert!(before.contains(&format!("@string/widget_{id}_about\"")), "{kind:?}");
        assert!(before.contains(&format!("@drawable/widget_{id}\"")), "{kind:?}");
        let has_to_do_with_the_button =
            |line: &&str| line.contains("android:configure") || line.contains("android:widgetFeatures");
        let button: Vec<&str> = since.lines().filter(has_to_do_with_the_button).map(str::trim).collect();
        let settings = r#"android:configure="io.github.bitmvk.weathernot.WidgetSettings""#;
        assert_eq!(button, [settings, r#"android:widgetFeatures="reconfigurable|configuration_optional" />"#]);
        let rest = |text: &str| -> Vec<String> {
            let lines = text.lines().filter(|line| !has_to_do_with_the_button(line));
            lines.map(|line| line.trim_end_matches(" />").to_owned()).collect()
        };
        assert_eq!(rest(before), rest(since), "{kind:?}");
    }
}

#[test]
fn the_button_that_opens_the_settings_uses_a_link_the_app_knows() {
    let kotlin = include_str!("../../../android/src/WidgetSettings.kt");
    let link = between(kotlin, "toApp(this, \"", "\"").replace("$id", "12");
    assert_eq!(link, Tap::Setup(12).link());
}

#[test]
fn a_widget_starts_as_round_and_as_dark_as_the_first_drawing() {
    let start = include_str!("../../../android/res/drawable/widget_start.xml");
    assert!(start.contains(&format!(r#"android:radius="{ROUND}dp""#)));
    let night = between(include_str!("../../../android/res/values/launch.xml"), r##"<color name="night">#"##, "<");
    assert_eq!(rgb(u32::from_str_radix(night, 16).unwrap()), Look::sample(Scene::Night).sky);
}

#[test]
fn r8_keeps_what_the_other_side_looks_up_by_name() {
    let kept = include_str!("../../../android/keep.pro");
    let jni = include_str!("../../home_screen.rs");
    for class in ["MainActivity", "Appearance", "Widgets", "Widgets$Display"] {
        assert!(kept.contains(&format!("-keep class io.github.bitmvk.weathernot.{class} {{ *; }}")), "{class}");
    }
    for function in ["draw", "fetch", "followThePhone"] {
        assert!(WIDGETS.contains(&format!("private external fun {function}(")));
        assert!(jni.contains(&format!("fn Java_io_github_bitmvk_weathernot_Widgets_{function}(")));
    }
    assert!(WIDGETS.contains("fun show(id: Int, pixelsOfEachPicture: Array<ByteBuffer>, zonesOfEachPicture: String)"));
    assert!(jni.contains(r#""(I[Ljava/nio/ByteBuffer;Ljava/lang/String;)V""#));
}

#[test]
fn both_sides_give_the_answers_about_the_location_the_same_numbers() {
    let status = |name: &str| -> i32 {
        between(MAIN_ACTIVITY, &format!("const val {name} = "), "\n").parse().expect("a whole number")
    };
    assert_eq!(status("FOUND"), 0);
    assert_eq!(Locating::from(status("DENIED")), Locating::Denied);
    assert_eq!(Locating::from(status("NOT_FOUND")), Locating::Unavailable);
}
