use crate::entity::Entity;

pub trait AggregateRoot: Entity + Clone {}

#[cfg(test)]
pub(crate) mod tests {
    pub(crate) mod fixture {
        use crate::aggregate_root::AggregateRoot;
        use crate::entity::Entity;
        use crate::identifier::tests::fixture::Identity;
        use crate::layer::DomainLayer;
        use crate::layer::Layer;

        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Copy, Default)]
        pub(crate) struct Aggregate {
            identity: Identity,
            value_object: u32,
        }

        impl From<Identity> for Aggregate {
            fn from(identity: Identity) -> Self {
                let value_object: u32 = 0;
                Self {
                    identity,
                    value_object,
                }
            }
        }

        impl From<(Identity, u32)> for Aggregate {
            fn from((identity, value_object): (Identity, u32)) -> Self {
                Self {
                    identity,
                    value_object,
                }
            }
        }

        impl Aggregate {
            pub(crate) fn value_object(&self) -> u32 {
                self.value_object
            }
        }

        impl Layer for Aggregate {
            type Layer = DomainLayer;
        }

        impl Entity for Aggregate {
            type Identity = Identity;

            fn identity(&self) -> &Self::Identity {
                &self.identity
            }
        }

        impl AggregateRoot for Aggregate {}
    }
}
