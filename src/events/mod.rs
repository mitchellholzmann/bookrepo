use laravel::event::Event;

use crate::models::Ending;

#[derive(Event)]
pub struct ExampleEvent {
    pub id: u64,
}

/// The payment for a membership failed, and Stripe is going to try it again.
#[derive(Event)]
pub struct MembershipFellBehind {
    pub membership_id: u64,
}

/// A membership that was running came to an end.
#[derive(Event)]
pub struct MembershipEnded {
    pub membership_id: u64,
    pub why: Ending,
}

/// Someone paid for a donation to a writer.
#[derive(Event)]
pub struct DonationReceived {
    pub donation_id: u64,
}

/// Someone paid for a contribution to the chapter goals of a story.
#[derive(Event)]
pub struct ContributionReceived {
    pub contribution_id: u64,
}

/// A reader paid for a chapter, a whole story or a book.
#[derive(Event)]
pub struct PurchasePaid {
    pub purchase_id: u64,
}

/// Money went back to someone who paid.
#[derive(Event)]
pub struct RefundGiven {
    pub refund_id: u64,
}

/// A reader got back the points they put into a goal that was cancelled.
#[derive(Event)]
pub struct PointsReturned {
    pub entry_id: u64,
}
