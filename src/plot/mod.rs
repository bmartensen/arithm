pub mod field;
pub mod marching;
pub mod sampler;

pub use field::{
    Field2DRender, Implicit2DRender, colormap_viridis, evaluate_field_2d, evaluate_implicit_2d,
};
pub use marching::extract_contour_polylines;
pub use sampler::{
    DEFAULT_T_MAX, DEFAULT_T_MIN, DEFAULT_X_MAX, DEFAULT_X_MIN, estimate_y_bounds,
    sample_explicit_1d, sample_parametric, sample_polar,
};
