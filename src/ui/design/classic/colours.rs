use crate::ui::palette::{Mood, Paper, Rgb, WATER, WHITE, heat, heat_on_light_paper, rgb};
use crate::ui::parts::SkyInks;
use crate::ui::sky::Look;
use crate::units::{Celsius, ZeroToOne};
use crate::weather::sun::SunHeight;
use rune::Color;

#[derive(Clone, Copy)]
pub struct Colours {
    pub paper: Paper,
    mood: Mood,
    pub ground: Rgb,
    pub ink: Rgb,
    pub card: Color,
    pub trough: Color,
    pub calendar: Rgb,
    pub water: Rgb,
    pub rain_in_words: Rgb,
    pub icons: SkyInks,
    pub sun_on_the_horizon: Rgb,
    pub glow: Color,
    pub heat: fn(Celsius) -> Rgb,
    pub heat_as_a_fill: fn(Celsius) -> Rgb,
}

impl Colours {
    pub fn under(look: &Look, paper: Paper) -> Colours {
        let mood = look.mood;
        let (ground, ink, sun_on_the_horizon) = (mood.foot(paper), paper.ink(), mood.sun_on_the_ground(paper));
        match paper {
            Paper::Light => Colours {
                paper,
                mood,
                ground,
                ink,
                card: WHITE.alpha(0.72),
                trough: ink.alpha(0.1),
                calendar: ground.mix(WHITE, 0.5),
                water: rgb(0x3E8BC6),
                rain_in_words: rgb(0x22608F),
                icons: SkyInks { cloud: rgb(0x566B7F), rain: rgb(0x2875B4), gold: sun_on_the_horizon },
                sun_on_the_horizon,
                glow: rgb(0x3E8BC6).alpha(0.34),
                heat: heat_on_light_paper,
                heat_as_a_fill: |temperature| heat(temperature).mix(heat_on_light_paper(temperature), 0.12),
            },
            Paper::Dark => Colours {
                paper,
                mood,
                ground,
                ink,
                card: ink.alpha(0.09),
                trough: ink.alpha(0.14),
                calendar: ground.mix(rgb(0), 0.22),
                water: WATER,
                rain_in_words: rgb(0xBFE2FF),
                icons: SkyInks { cloud: ink, rain: rgb(0xBFE2FF), gold: rgb(0xFFD27A) },
                sun_on_the_horizon,
                glow: ink.alpha(0.27),
                heat,
                heat_as_a_fill: heat,
            },
        }
    }

    pub fn light_and_ground_under_the_hours(&self, sun: SunHeight) -> [Rgb; 2] {
        self.mood.light_and_ground_under_the_hours(sun, self.paper)
    }

    pub fn faint_on_the_sky(&self, look: &Look, wanted: ZeroToOne) -> Color {
        match self.paper {
            Paper::Light => look.ink.as_faint_as_readable_on(look.sky, wanted),
            Paper::Dark => look.ink.alpha(wanted),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::barry::Scene;
    use crate::ui::palette::LEAST_CONTRAST_OF_WORDS;

    const SCENES_OF_EVERY_MOOD: [Scene; 6] =
        [Scene::Sunny, Scene::Hot, Scene::Cloudy, Scene::Fog, Scene::Snow, Scene::Storm];

    #[test]
    fn blue_words_and_the_calendar_are_readable_on_both_papers() {
        for (scene, paper) in
            SCENES_OF_EVERY_MOOD.into_iter().flat_map(|scene| [(scene, Paper::Light), (scene, Paper::Dark)])
        {
            let colours = Colours::under(&Look::sample(scene).over(paper), paper);
            let is_readable = |ink: Rgb, ground: Rgb| ink.contrast(ground) >= LEAST_CONTRAST_OF_WORDS;
            assert!(is_readable(colours.rain_in_words, colours.ground), "{scene:?} {paper:?}: rain");
            assert!(is_readable(colours.ink, colours.calendar), "{scene:?} {paper:?}: calendar");
        }
    }

    #[test]
    fn icons_stand_out_from_both_papers_at_every_hour() {
        const LEAST_CONTRAST_OF_AN_ICON: f32 = 3.0;
        for (scene, paper) in
            SCENES_OF_EVERY_MOOD.into_iter().flat_map(|scene| [(scene, Paper::Light), (scene, Paper::Dark)])
        {
            let colours = Colours::under(&Look::sample(scene).over(paper), paper);
            let SkyInks { cloud, rain, gold } = colours.icons;
            for degrees in (-20..60).map(|degrees| degrees as f32) {
                let grounds = colours.light_and_ground_under_the_hours(SunHeight { degrees, is_climbing: true });
                for (ink, ground) in [cloud, rain, gold].into_iter().flat_map(|ink| grounds.map(|ground| (ink, ground)))
                {
                    let contrast = ink.contrast(ground);
                    assert!(contrast >= LEAST_CONTRAST_OF_AN_ICON, "{scene:?} {paper:?} {degrees}: {ink:?} {contrast}");
                }
            }
        }
    }

    #[test]
    fn faint_words_are_readable_at_every_hour_on_light_paper() {
        const FAINTEST_WORDS: ZeroToOne = 0.72;
        for scene in SCENES_OF_EVERY_MOOD {
            let colours = Colours::under(&Look::sample(scene).over(Paper::Light), Paper::Light);
            for degrees in -20..60 {
                let sun = SunHeight { degrees: degrees as f32, is_climbing: false };
                for ground in colours.light_and_ground_under_the_hours(sun) {
                    let contrast = ground.mix(colours.ink, FAINTEST_WORDS).contrast(ground);
                    assert!(contrast >= LEAST_CONTRAST_OF_WORDS, "{scene:?} {degrees}: {contrast}");
                }
            }
        }
    }

    #[test]
    fn words_on_the_sky_of_a_light_look_are_readable_on_the_darkest_part_of_its_clouds() {
        const DARKEST_PART_OF_A_CLOUD: Rgb = rgb(0x1F1F1F);
        for scene in SCENES_OF_EVERY_MOOD {
            let look = Look::sample(scene).over(Paper::Light);
            let shadow =
                Rgb(std::array::from_fn(|i| look.sky.0[i] - DARKEST_PART_OF_A_CLOUD.0[i] * look.effects.cloud));
            let contrast = look.ink.contrast(shadow);
            assert!(contrast >= LEAST_CONTRAST_OF_WORDS, "{scene:?}: {contrast}");
        }
    }

    #[test]
    fn faint_words_are_only_as_strong_as_they_must_be() {
        let look = Look::sample(Scene::Storm).over(Paper::Light);
        assert_eq!(look.ink.as_faint_as_readable_on(look.ink, 0.6), look.ink.alpha(1.0), "nothing helps");
        assert_eq!(WHITE.as_faint_as_readable_on(rgb(0), 0.6), WHITE.alpha(0.6), "already readable");
    }
}
