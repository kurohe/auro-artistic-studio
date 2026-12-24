use super::wrap;

#[test]
fn turns_wrap_round() {
    assert_eq!(wrap(190.0), -170.0);
    assert_eq!(wrap(-190.0), 170.0);
    assert_eq!(wrap(45.0), 45.0);
}
