use std::{str::FromStr, fmt::Display};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Prefix {
    None,

    Deca,
    Hecto,
    Kilo,
    Mega,
    Giga,
    Tera,
    Peta,
    Exa,

    Deci,
    Centi,
    Milli,
    Micro,
    Nano,
    Pico,
    Femto,
}

impl Prefix {
    pub fn magnitude(&self) -> i32 {
        match self {
            Prefix::None => 0,
            Prefix::Deca => 1,
            Prefix::Hecto => 2,
            Prefix::Kilo => 3,
            Prefix::Mega => 6,
            Prefix::Giga => 9,
            Prefix::Tera => 12,
            Prefix::Peta => 15,
            Prefix::Exa => 18,
            Prefix::Deci => -1,
            Prefix::Centi => -2,
            Prefix::Milli => -3,
            Prefix::Micro => -6,
            Prefix::Nano => -9,
            Prefix::Pico => -12,
            Prefix::Femto => -15,
        }
    }

    pub fn smaller(&self) -> Option<(Self, i32)> {
        let pre = match self {
            Prefix::None => Self::Deci,
            Prefix::Deca => Self::None,
            Prefix::Hecto => Self::Deca,
            Prefix::Kilo => Self::Hecto,
            Prefix::Mega => Self::Kilo,
            Prefix::Giga => Self::Mega,
            Prefix::Tera => Self::Giga,
            Prefix::Peta => Self::Tera,
            Prefix::Exa => Self::Exa,
            Prefix::Deci => Self::Centi,
            Prefix::Centi => Self::Milli,
            Prefix::Milli => Self::Micro,
            Prefix::Micro => Self::Nano,
            Prefix::Nano => Self::Pico,
            Prefix::Pico => Self::Femto,
            Prefix::Femto => return None,
        };

        let diff = self.magnitude() - pre.magnitude();

        Some((pre, diff))
    }

    pub fn larger(&self) -> Option<(Self, i32)> {
        let pre = match self {
            Prefix::None => Self::Deca,
            Prefix::Deca => Self::Hecto,
            Prefix::Hecto => Self::Kilo,
            Prefix::Kilo => Self::Mega,
            Prefix::Mega => Self::Giga,
            Prefix::Giga => Self::Tera,
            Prefix::Tera => Self::Peta,
            Prefix::Peta => Self::Exa,
            Prefix::Exa => return None,
            Prefix::Deci => Self::None,
            Prefix::Centi => Self::Deci,
            Prefix::Milli => Self::Centi,
            Prefix::Micro => Self::Milli,
            Prefix::Nano => Self::Micro,
            Prefix::Pico => Self::Nano,
            Prefix::Femto => Self::Pico,
        };

        let diff = self.magnitude() - pre.magnitude();

        Some((pre, diff))
    }

    pub fn iterator() -> impl Iterator<Item = Self> {
        use Prefix::*;

        [
            None, Deca, Hecto, Kilo, Mega, Giga, Tera, Peta, Exa, Deci, Centi, Milli, Micro, Nano,
            Pico, Femto,
        ]
        .iter()
        .copied()
    }

    pub fn repr(&self) -> &'static [&'static str] {
        use Prefix::*;

        match self {
            None => &[""],

            Deca => &["deca", "da"],
            Hecto => &["hecto", "h"],
            Kilo => &["kilo", "k"],
            Mega => &["mega", "M"],
            Giga => &["giga", "G"],
            Tera => &["tera", "T"],
            Peta => &["peta", "P"],
            Exa => &["exa", "E"],

            Deci => &["deci", "d"],
            Centi => &["centi", "c"],
            Milli => &["milli", "m"],
            Micro => &["micro"],
            Nano => &["nano", "n"],
            Pico => &["pico", "p"],
            Femto => &["femto", "f"],
        }
    }

    pub fn starts_with(s: &str) -> (Self, &str) {
        for prefix in Self::iterator() {
            if prefix == Self::None {
                continue;
            }

            for repr in prefix.repr() {
                if let Some(rest) = s.strip_prefix(repr) {
                    return (prefix, rest);
                }
            }
        }

        (Prefix::None, s)
    }
}

impl FromStr for Prefix {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "deca" | "da" => Prefix::Deca,
            "hecto" | "h" => Prefix::Hecto,
            "kilo" | "k" => Prefix::Kilo,
            "mega" | "M" => Prefix::Mega,
            "giga" | "G" => Prefix::Giga,
            "tera" | "T" => Prefix::Tera,
            "peta" | "P" => Prefix::Peta,
            "exa" | "E" => Prefix::Exa,

            "deci" | "d" => Prefix::Deci,
            "centi" | "c" => Prefix::Centi,
            "milli" | "m" => Prefix::Milli,
            "micro" => Prefix::Micro,
            "nano" | "n" => Prefix::Nano,
            "pico" | "p" => Prefix::Pico,
            "femto" | "f" => Prefix::Femto,

            _ => return Err(()),
        })
    }
}

impl Display for Prefix {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let prefix = match self {
            Prefix::None => "",
            Prefix::Deca => "da",
            Prefix::Hecto => "h",
            Prefix::Kilo => "k",
            Prefix::Mega => "M",
            Prefix::Giga => "G",
            Prefix::Tera => "T",
            Prefix::Peta => "P",
            Prefix::Exa => "E",
            Prefix::Deci => "d",
            Prefix::Centi => "c",
            Prefix::Milli => "m",
            Prefix::Micro => "μ",
            Prefix::Nano => "n",
            Prefix::Pico => "p",
            Prefix::Femto => "f",
        };

        write!(f, "{}", prefix)
    }
}
