use crate::Edit;

pub mod blank_line_before_comment;

pub trait Rule {
    fn name(&self) -> &'static str;
    fn apply(&self, source: &str, ast: &syn::File) -> Vec<Edit>;
}

pub fn rules() -> Vec<Box<dyn Rule>> {
    vec![Box::new(blank_line_before_comment::BlankLineBeforeComment)]
}
