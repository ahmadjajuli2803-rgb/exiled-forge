use std::fmt;

use serde::{Deserialize, Serialize};

macro_rules! define_id_newtype {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(id: impl Into<String>) -> Self {
                Self(id.into())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                self.as_str()
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self(value.to_owned())
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

define_id_newtype!(ItemId);
define_id_newtype!(EnemyId);
define_id_newtype!(QuestId);
define_id_newtype!(NpcId);
define_id_newtype!(DialogueId);
define_id_newtype!(RecipeId);
define_id_newtype!(RegionId);
define_id_newtype!(ClassId);
define_id_newtype!(SkillId);
define_id_newtype!(CompanionId);
