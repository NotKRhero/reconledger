//! Newtypes for primary keys, so ids cannot be swapped by accident.

use serde::{Deserialize, Serialize};

macro_rules! id_type {
    ($(#[$outer:meta])* $name:ident) => {
        $(#[$outer])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        pub struct $name(pub i64);

        impl $name {
            /// Build the id from a raw SQLite row id.
            pub fn new(value: i64) -> Self {
                Self(value)
            }

            /// Return the raw SQLite row id.
            pub fn get(self) -> i64 {
                self.0
            }
        }

        impl From<i64> for $name {
            fn from(value: i64) -> Self {
                Self(value)
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}

id_type!(
    /// Identifier of a row in `targets`.
    TargetId
);
id_type!(
    /// Identifier of a row in `subdomains`.
    SubdomainId
);
id_type!(
    /// Identifier of a row in `endpoints`.
    EndpointId
);
id_type!(
    /// Identifier of a row in `params`.
    ParamId
);
id_type!(
    /// Identifier of a row in `notes`.
    NoteId
);
id_type!(
    /// Identifier of a row in `http_raw`.
    HttpRawId
);
id_type!(
    /// Identifier of a row in `screenshots`.
    ScreenshotId
);
id_type!(
    /// Identifier of a row in `findings`.
    FindingId
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_i64() {
        let id = TargetId::new(7);
        assert_eq!(id.get(), 7);
        assert_eq!(TargetId::from(7), id);
        assert_eq!(id.to_string(), "7");
        assert_eq!(EndpointId::new(3).get(), 3);
    }
}
