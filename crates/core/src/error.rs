//! Errors returned by the model. Nothing in this crate panics on user input.

use std::fmt;

/// Why a slip plane was not computed. A rejected slip plane is never
/// repaired; a search skips it and counts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reject {
    /// The slip plane does not pass below the surface anywhere.
    NoSoil,
    /// The slip plane leaves the model through a side or through the base.
    LeavesModel,
    /// A slip plane given as a polyline comes above the surface between
    /// its ends. (A circle that does so cuts off several bodies, and each
    /// is computed.)
    CutsSurface,
    /// The slip plane does not start and end on the surface: a polyline
    /// with an end above or below it, or a circle so deep that its lower
    /// half ends inside the soil.
    EndsNotOnSurface,
    /// The body above a slip plane of two circles does not reach over
    /// both centres: it has no part on one of the circles.
    NotBothCircles,
    /// The slip plane crosses a forbidden line.
    CrossesForbiddenLine,
    /// The entry or the exit point lies outside the zone asked for.
    OutsideZone,
    /// Two slice bases next to each other make a sharper angle than the
    /// minimum asked for (Spencer).
    TooSharp,
    /// Less of the thrust line lies inside the body than asked for
    /// (Spencer).
    ThrustOutside,
    /// The highest slice is lower than the minimum depth asked for.
    TooShallow,
    /// The slip plane is shorter than the minimum length asked for.
    TooShort,
    /// The body slides the other way than the direction asked for.
    WrongDirection,
    /// The driving moment is zero: nothing makes the body slide.
    NoDrivingMoment,
    /// The iteration for the factor of safety did not converge.
    NoConvergence,
}

impl fmt::Display for Reject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Reject::NoSoil => "it does not pass below the surface",
            Reject::LeavesModel => "it leaves the model through a side or the base",
            Reject::CutsSurface => "it crosses the surface more than twice",
            Reject::EndsNotOnSurface => "it does not start and end on the surface",
            Reject::NotBothCircles => "the sliding body does not reach over both circle centres",
            Reject::CrossesForbiddenLine => "it crosses a forbidden line",
            Reject::OutsideZone => "its entry or exit point lies outside the zone asked for",
            Reject::TooSharp => "it has a sharper bend than the minimum angle between slice bases",
            Reject::ThrustOutside => "too little of the thrust line lies inside the body",
            Reject::TooShallow => "it is shallower than the minimum depth",
            Reject::TooShort => "it is shorter than the minimum length",
            Reject::WrongDirection => "the body slides the other way than asked for",
            Reject::NoDrivingMoment => "there is no driving moment",
            Reject::NoConvergence => "the factor of safety did not converge",
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// The input is outside what the model accepts. The message names the
    /// item and the rule it breaks.
    InvalidInput(String),
    /// The slip plane cannot be computed on this geometry.
    Rejected(Reject),
    /// A search ended without a slip plane that could be computed. The
    /// input is valid; the message says why the slip planes were rejected.
    NoSlipPlane(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
            Error::Rejected(why) => write!(f, "slip plane rejected: {why}"),
            Error::NoSlipPlane(msg) => write!(f, "no slip plane: {msg}"),
        }
    }
}

impl std::error::Error for Error {}

/// `Err(InvalidInput)` unless `ok`. The message is only built on failure.
pub(crate) fn require(ok: bool, msg: impl FnOnce() -> String) -> Result<(), Error> {
    if ok {
        Ok(())
    } else {
        Err(Error::InvalidInput(msg()))
    }
}

/// Finite and strictly positive. NaN fails.
pub(crate) fn positive(v: f64) -> bool {
    v.is_finite() && v > 0.0
}
