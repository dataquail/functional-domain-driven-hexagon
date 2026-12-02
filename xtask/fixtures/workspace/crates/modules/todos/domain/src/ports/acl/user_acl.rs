pub trait UserAcl {
    fn exists(&self, id: u128) -> bool;
}
