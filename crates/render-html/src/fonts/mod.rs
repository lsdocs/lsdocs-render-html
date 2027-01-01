//! The fonts of a theme: settings that name a font, and the files it has.
//!
//! Every font with files is a stylesheet with `@font-face` rules beside the
//! files it names: one that the theme ships, one from Fontsource, or one of
//! the project.

pub mod reference;
pub mod source;
pub mod stylesheet;
