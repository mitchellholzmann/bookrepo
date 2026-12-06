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

/// Someone paid for a donation to a writer.
#[derive(Event)]
pub struct DonationReceived {
    pub donation_id: u64,
}
