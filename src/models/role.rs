use spatie_permission::Identifier;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Admin,
    Writer,
}

impl Role {
    pub const ALL: [Role; 2] = [Role::Admin, Role::Writer];

    pub fn name(self) -> &'static str {
        match self {
            Role::Admin => "admin",
            Role::Writer => "writer",
        }
    }
}

impl From<Role> for Identifier {
    fn from(role: Role) -> Self {
        role.name().into()
    }
}
