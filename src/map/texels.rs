use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct Texels {
    size: [u32; 2],
    rgba: Arc<Vec<u8>>,
}

impl Texels {
    pub fn new(size: [u32; 2], rgba: Vec<u8>) -> Texels {
        assert_eq!(rgba.len(), size[0] as usize * size[1] as usize * 4, "four bytes for each of {size:?}");
        Texels { size, rgba: Arc::new(rgba) }
    }

    pub fn see_through() -> Texels {
        Texels::new([1; 2], vec![0; 4])
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    pub fn into_rgba(self) -> Vec<u8> {
        Arc::unwrap_or_clone(self.rgba)
    }

    pub fn address(&self) -> usize {
        Arc::as_ptr(&self.rgba) as usize
    }

    pub fn has_another_owner(&self) -> bool {
        Arc::strong_count(&self.rgba) > 1
    }
}

impl PartialEq for Texels {
    fn eq(&self, other: &Texels) -> bool {
        Arc::ptr_eq(&self.rgba, &other.rgba)
    }
}
