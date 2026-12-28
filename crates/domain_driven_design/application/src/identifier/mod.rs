use crate::value_object::ValueObject;
use core::hash::Hash;

pub trait Identifier: ValueObject + Hash {}

#[cfg(test)]
pub(crate) mod tests {
    pub(crate) mod fixture {
        use crate::identifier::Identifier;
        use crate::layer::DomainLayer;
        use crate::layer::Layer;
        use crate::value_object::ValueObject;

        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Copy, Default)]
        pub(crate) struct Identity {
            identifier: u32,
        }

        impl From<u32> for Identity {
            fn from(identifier: u32) -> Self {
                Self { identifier }
            }
        }

        impl Layer for Identity {
            type Layer = DomainLayer;
        }

        impl ValueObject for Identity {}

        impl Identifier for Identity {}
    }
}
