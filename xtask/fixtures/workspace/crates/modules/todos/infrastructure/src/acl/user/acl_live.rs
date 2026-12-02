use todos_domain::ports::acl::user_acl::UserAcl;
use todos_imports::user_access_queries;

pub struct UserAclLive;

impl UserAcl for UserAclLive {
    fn exists(&self, id: u128) -> bool {
        let _ = user_access_queries::NAME;
        id > 0
    }
}
