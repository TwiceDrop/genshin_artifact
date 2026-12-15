//! Enclose the actual rounded operations of a score, in their original order.
//! IEEE addition and multiplication on finite inputs are monotone along
//! each axis (with the direction set by the other operand's sign). Thus
//! evaluating the appropriate corners bounds the *floating-point* result.
//! Do not replace division by a reciprocal or reassociate expressions.
use std::ops::{Add, Div, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Interval {
    pub lo: f64,
    pub hi: f64,
}

impl Interval {
    // Invalidity is sticky. A later clamp or multiplication by zero must
    // never hide an eager subexpression that may fail for a real build.
    const INVALID: Self = Self {
        lo: f64::NAN,
        hi: f64::NAN,
    };

    #[inline]
    pub fn new(lo: f64, hi: f64) -> Self {
        let v = Self { lo, hi };
        if v.finite() {
            v
        } else {
            Self::INVALID
        }
    }

    #[inline]
    pub fn point(value: f64) -> Self {
        Self::new(value, value)
    }

    #[inline]
    pub fn finite(self) -> bool {
        self.lo.is_finite() && self.hi.is_finite() && self.lo <= self.hi
    }

    #[inline]
    pub fn min(self, rhs: Self) -> Self {
        if !self.finite() || !rhs.finite() {
            return Self::INVALID;
        }
        Self::new(self.lo.min(rhs.lo), self.hi.min(rhs.hi))
    }

    #[inline]
    pub fn max(self, rhs: Self) -> Self {
        if !self.finite() || !rhs.finite() {
            return Self::INVALID;
        }
        Self::new(self.lo.max(rhs.lo), self.hi.max(rhs.hi))
    }

    #[inline]
    pub fn clamp(self, lo: f64, hi: f64) -> Self {
        if lo > hi {
            return Self::INVALID;
        }
        self.max(Self::point(lo)).min(Self::point(hi))
    }

    #[inline]
    pub fn hull(self, rhs: Self) -> Self {
        if !self.finite() || !rhs.finite() {
            return Self::INVALID;
        }
        Self::new(self.lo.min(rhs.lo), self.hi.max(rhs.hi))
    }
}

impl Neg for Interval {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.hi, -self.lo)
    }
}
impl Add for Interval {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self::new(self.lo + rhs.lo, self.hi + rhs.hi)
    }
}
impl Sub for Interval {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.lo - rhs.hi, self.hi - rhs.lo)
    }
}
impl Mul for Interval {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: Self) -> Self {
        if self.lo >= 0. && rhs.lo >= 0. {
            return Self::new(self.lo * rhs.lo, self.hi * rhs.hi);
        }
        let (a, b, c, d) = (
            self.lo * rhs.lo,
            self.lo * rhs.hi,
            self.hi * rhs.lo,
            self.hi * rhs.hi,
        );
        Self::new(a.min(b).min(c.min(d)), a.max(b).max(c.max(d)))
    }
}
impl Div for Interval {
    type Output = Self;
    #[inline]
    fn div(self, rhs: Self) -> Self {
        if rhs.hi < 0. {
            return -self / -rhs;
        }
        if rhs.lo <= 0. {
            return Self::INVALID;
        }
        Self::new(
            self.lo / if self.lo < 0. { rhs.lo } else { rhs.hi },
            self.hi / if self.hi < 0. { rhs.hi } else { rhs.lo },
        )
    }
}

macro_rules! scalar_ops {
    ($op:ident, $method:ident) => {
        impl $op<f64> for Interval {
            type Output = Interval;
            #[inline]
            fn $method(self, rhs: f64) -> Interval {
                self.$method(Interval::point(rhs))
            }
        }
        impl $op<Interval> for f64 {
            type Output = Interval;
            #[inline]
            fn $method(self, rhs: Interval) -> Interval {
                Interval::point(self).$method(rhs)
            }
        }
    };
}
scalar_ops!(Add, add);
scalar_ops!(Sub, sub);
scalar_ops!(Mul, mul);
scalar_ops!(Div, div);
