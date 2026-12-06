use laravel::event::Event;

#[derive(Event)]
pub struct ExampleEvent {
    pub id: u64,
}

/// The payment for a membership failed, and Stripe is going to try it again.
#[derive(Event)]
pub struct MembershipFellBehind {
    pub membership_id: u64,
}
