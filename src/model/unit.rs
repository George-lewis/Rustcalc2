use std::{fmt::Display, str::FromStr};

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Eq, Ord, Hash)]
pub enum Unit {
    Second,
    Meter,
    Kilogram,
    Gram,
    Ampere,
    Kelvin,
    Mol,
    Candela,
    Radian,
    Hertz,
    Newton,
    Pascal,
    Joule,
    Watt,
    Volt,
    Celsius,
    Minute,
    Hour,
    Day,
    Degree,
    Litre,
}

impl FromStr for Unit {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        use Unit::*;

        let unit = match s {
            "seconds" | "s" => Second,
            "meters" | "m" => Meter,
            "grams" | "g" => Gram,
            "amperes" | "amps" | "A" => Ampere,
            "kelvin" | "K" => Kelvin,
            "mols" => Mol,
            "candelas" | "cd" => Candela,

            "radians" | "rad" => Radian,
            "hertz" | "Hz" => Hertz,
            "newton" | "N" => Newton,
            "pascals" | "Pa" => Pascal,
            "joules" | "J" => Joule,
            "watts" | "W" => Watt,
            "volts" | "V" => Volt,

            "celscius" | "C" => Celsius,

            "minutes" | "min" => Minute,
            "hours" | "h" => Hour,
            "days" | "d" => Day,

            "degrees" | "deg" => Degree,

            "liter" | "litre" | "L" => Litre,

            _ => return Err(()),
        };

        Ok(unit)
    }
}

impl Display for Unit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Unit::Second => "s",
            Unit::Meter => "m",
            Unit::Kilogram => "Kg",
            Unit::Gram => "g",
            Unit::Ampere => "A",
            Unit::Kelvin => "K",
            Unit::Mol => "mol",
            Unit::Candela => "cd",
            Unit::Radian => "rad",
            Unit::Hertz => "Hz",
            Unit::Newton => "N",
            Unit::Pascal => "Pa",
            Unit::Joule => "J",
            Unit::Watt => "W",
            Unit::Volt => "V",
            Unit::Celsius => "C",
            Unit::Minute => "m",
            Unit::Hour => "h",
            Unit::Day => "d",
            Unit::Degree => "deg",
            Unit::Litre => "L",
        };

        write!(f, "{}", s)
    }
}

#[derive(Debug)]
pub enum Derivation {
    Irreducible,
    Derivation(&'static [(Unit, i64)]),
}

impl Unit {
    pub fn derivation(&self) -> Derivation {
        match self {
            Unit::Second => Derivation::Irreducible,
            Unit::Meter => Derivation::Irreducible,
            Unit::Kilogram => Derivation::Irreducible,
            Unit::Gram => Derivation::Irreducible,
            Unit::Ampere => Derivation::Irreducible,
            Unit::Kelvin => Derivation::Irreducible,
            Unit::Mol => Derivation::Irreducible,
            Unit::Candela => Derivation::Irreducible,

            Unit::Radian => Derivation::Irreducible,
            Unit::Hertz => Derivation::Derivation(&[(Unit::Second, -1)]),
            Unit::Newton => {
                Derivation::Derivation(&[(Unit::Kilogram, 1), (Unit::Meter, 1), (Unit::Second, -2)])
            }
            Unit::Pascal => Derivation::Derivation(&[
                (Unit::Kilogram, 1),
                (Unit::Meter, -1),
                (Unit::Second, -2),
            ]),
            Unit::Joule => {
                Derivation::Derivation(&[(Unit::Kilogram, 1), (Unit::Meter, 2), (Unit::Second, -2)])
            }
            Unit::Watt => {
                Derivation::Derivation(&[(Unit::Kilogram, 1), (Unit::Meter, 2), (Unit::Second, -3)])
            }
            Unit::Volt => Derivation::Derivation(&[
                (Unit::Kilogram, 1),
                (Unit::Meter, 2),
                (Unit::Second, -3),
                (Unit::Ampere, -1),
            ]),
            Unit::Celsius => Derivation::Irreducible,
            Unit::Minute => Derivation::Irreducible,
            Unit::Hour => Derivation::Irreducible,
            Unit::Day => Derivation::Irreducible,
            Unit::Degree => Derivation::Irreducible,
            Unit::Litre => Derivation::Irreducible,
        }
    }
}

