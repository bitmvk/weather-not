use rune::{ElementShader, Live, ShaderSpec, ShaderUniforms};
use std::fmt::Write;
use std::sync::OnceLock;

const MOST_FLOATS_THAT_RUNE_SENDS: usize = 64;

pub struct Constant(pub &'static str, pub f32);

pub struct Source {
    pub wgsl: &'static str,
    pub constants: &'static [Constant],
    pub compiled: OnceLock<ShaderSpec>,
}

impl Source {
    pub const fn new(wgsl: &'static str, constants: &'static [Constant]) -> Source {
        Source { wgsl, constants, compiled: OnceLock::new() }
    }
}

#[derive(Default)]
pub struct Parameters {
    first_index_by_name: Vec<(&'static str, usize)>,
    count: usize,
    values: ShaderUniforms,
}

impl Parameters {
    pub fn with(mut self, name: &'static str, values: &[f32]) -> Parameters {
        self.add(name, values.len());
        self.values = values.iter().fold(self.values, |all, &value| all.f32(value));
        self
    }

    pub fn with_live(mut self, name: &'static str, value: &Live<f32>) -> Parameters {
        self.add(name, 1);
        self.values = self.values.live_f32(value);
        self
    }

    fn add(&mut self, name: &'static str, count: usize) {
        self.first_index_by_name.push((name, self.count));
        self.count += count;
        assert!(self.count <= MOST_FLOATS_THAT_RUNE_SENDS, "Rune leaves out {name}");
    }

    pub fn of(self, source: &'static Source) -> ElementShader {
        let compiled = source.compiled.get_or_init(|| ShaderSpec::new(self.header(source.constants) + source.wgsl));
        ElementShader::new(compiled).uniforms(self.values)
    }

    fn header(&self, constants: &[Constant]) -> String {
        let mut header = String::new();
        for (name, index) in &self.first_index_by_name {
            writeln!(header, "const {name}: u32 = {index}u;").expect("a string takes everything");
        }
        for Constant(name, value) in constants {
            writeln!(header, "const {name}: f32 = {value:?};").expect("a string takes everything");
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
        let header = "const COLOR: u32 = 0u;\nconst SUN: u32 = 3u;\nconst WIND: u32 = 4u;\nconst RADIUS: f32 = 18.0;\n";
        assert_eq!(parameters.header(&[Constant("RADIUS", 18.0)]), header);
    }
}
