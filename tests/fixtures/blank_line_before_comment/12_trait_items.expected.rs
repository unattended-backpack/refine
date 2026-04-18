pub trait T {

    /// A required method.
    fn a(&self);
    fn b(&self);

    /// An associated const.
    const N: usize;
}

impl T for () {

    /// Impl of a.
    fn a(&self) {}
    fn b(&self) {}

    /// Impl constant.
    const N: usize = 0;
}
