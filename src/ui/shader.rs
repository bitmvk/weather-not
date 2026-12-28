use rune::{ElementShader, Live, ShaderSpec, ShaderUniforms};
use std::fmt::Write;
use std::sync::OnceLock;

pub const MOST_PARAMETERS: usize = 64;

#[derive(Debug)]
pub struct Source {
    wgsl: &'static str,
    constants: &'static [(&'static str, f32)],
    kinds: &'static [(&'static str, u32)],
    compiled: OnceLock<ShaderSpec>,
}

impl Source {
    pub const fn new(wgsl: &'static str, constants: &'static [(&'static str, f32)]) -> Source {
        Source { wgsl, constants, kinds: &[], compiled: OnceLock::new() }
    }

    pub const fn telling_apart(mut self, kinds: &'static [(&'static str, u32)]) -> Source {
        self.kinds = kinds;
        self
    }
}

enum Value {
    Still(f32),
    Live(Live<f32>),
}

#[derive(Default)]
pub struct Parameters {
    first_index_by_name: Vec<(&'static str, usize)>,
    values: Vec<Value>,
}

impl Parameters {
    pub fn with(self, name: &'static str, values: &[f32]) -> Parameters {
        self.with_values(name, values.iter().map(|&value| Value::Still(value)))
    }

    pub fn with_live(self, name: &'static str, value: &Live<f32>) -> Parameters {
        self.with_values(name, [Value::Live(value.clone())])
    }

    fn with_values(mut self, name: &'static str, values: impl IntoIterator<Item = Value>) -> Parameters {
        self.first_index_by_name.push((name, self.values.len()));
        self.values.extend(values);
        assert!(self.values.len() <= MOST_PARAMETERS, "{name} is one too many");
        self
    }

    pub fn with_the_same_again(mut self, name: &'static str, add: impl FnOnce(Parameters) -> Parameters) -> Parameters {
        let start = self.values.len();
        let mut first_time = std::mem::take(&mut self.first_index_by_name);
        let mut all = add(self);
        let again = all.first_index_by_name.iter().map(|&(name, index)| (name, index - start));
        assert!(again.eq(first_time.iter().copied()), "{name} is laid out differently");
        first_time.push((name, start));
        all.first_index_by_name = first_time;
        all
    }

    pub fn of(self, source: &'static Source) -> ElementShader {
        let compiled = source.compiled.get_or_init(|| ShaderSpec::new(self.wgsl_of(source)));
        let uniforms = self.values.iter().fold(ShaderUniforms::default(), |all, value| match value {
            Value::Still(value) => all.f32(*value),
            Value::Live(value) => all.live_f32(value),
        });
        ElementShader::new(compiled).uniforms(uniforms)
    }

    pub fn layout(&self) -> &[(&'static str, usize)] {
        &self.first_index_by_name
    }

    pub fn now(&self) -> [f32; MOST_PARAMETERS] {
        std::array::from_fn(|i| match self.values.get(i) {
            Some(Value::Still(value)) => *value,
            Some(Value::Live(value)) => value.get(),
            None => 0.0,
        })
    }

    pub fn wgsl_of(&self, source: &Source) -> String {
        self.header(source.constants, source.kinds) + include_str!("shared.wgsl") + source.wgsl
    }

    fn header(&self, constants: &[(&'static str, f32)], kinds: &[(&'static str, u32)]) -> String {
        let mut header = String::new();
        for (name, index) in &self.first_index_by_name {
            writeln!(header, "const {name}: u32 = {index}u;").expect("a string takes everything");
        }
        for (name, value) in constants {
            writeln!(header, "const {name}: f32 = {value:?};").expect("a string takes everything");
        }
        for (name, kind) in kinds {
            writeln!(header, "const {name}: u32 = {kind}u;").expect("a string takes everything");
        }
        header
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shader_knows_every_parameter_by_the_name_it_has_here() {
        let parameters = Parameters::default().with("COLOR", &[0.1, 0.2, 0.3]).with("SUN", &[1.0]).with("WIND", &[0.5]);
        let header = "const COLOR: u32 = 0u;\nconst SUN: u32 = 3u;\nconst WIND: u32 = 4u;\nconst RADIUS: f32 = 18.0;\nconst ROUND: u32 = 2u;\n";
        assert_eq!(parameters.header(&[("RADIUS", 18.0)], &[("ROUND", 2)]), header);
    }

    #[test]
    fn a_second_card_has_the_layout_of_the_first_from_its_own_name_on() {
        let card = |all: Parameters| all.with("COLOR", &[0.1, 0.2, 0.3]).with("SUN", &[1.0]);
        let both = card(Parameters::default()).with_the_same_again("NEXT", card).with("SHARE", &[0.5]);
        let header = "const COLOR: u32 = 0u;\nconst SUN: u32 = 3u;\nconst NEXT: u32 = 4u;\nconst SHARE: u32 = 8u;\n";
        assert_eq!(both.header(&[], &[]), header);
    }
}
