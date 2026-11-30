use corvo_domain::{CodeSize, Settings};

#[test]
fn the_code_begins_at_13_pixels() {
    assert_eq!(Settings::default().code_size.px(), 13.);
}

#[test]
fn the_code_grows_and_shrinks_a_pixel_at_a_time() {
    let size = CodeSize::default();
    assert_eq!(size.bigger().px(), 14.);
    assert_eq!(size.smaller().px(), 12.);
    assert_eq!(size.bigger().smaller(), size);
}

#[test]
fn the_code_stops_at_its_smallest_and_biggest() {
    let smallest = CodeSize::new(CodeSize::SMALLEST);
    let biggest = CodeSize::new(CodeSize::BIGGEST);
    assert_eq!(smallest.smaller(), smallest);
    assert_eq!(biggest.bigger(), biggest);
}

#[test]
fn a_size_given_lands_on_a_pixel_within_the_bounds() {
    assert_eq!(CodeSize::new(14.4).px(), 14.);
    assert_eq!(CodeSize::new(2.).px(), CodeSize::SMALLEST);
    assert_eq!(CodeSize::new(400.).px(), CodeSize::BIGGEST);
    assert_eq!(CodeSize::new(f32::NAN), CodeSize::default());
}
