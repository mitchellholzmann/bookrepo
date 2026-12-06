import { Link } from '@inertiajs/react';

import { formatMoney } from '../lib/money';

/** The tier a reader can pay for to open something that is closed to them. */
export interface TierOffer {
    id: number;
    name: string;
    /** What a month costs, in cents. */
    price: number;
    currency: string;
    /** The membership the reader already pays this writer for. It changes tier, so that no second one starts. */
    membership: { id: number; can_change: boolean } | null;
}

const button =
    'rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900';

const textLink = 'text-sm font-medium text-zinc-900 underline underline-offset-4';

interface Props {
    offer: TierOffer;
    /** Shown as a plain link, for next to a button that comes first. */
    quiet?: boolean;
}

export default function TierOfferLink({ offer, quiet = false }: Props) {
    const className = quiet ? textLink : button;

    if (offer.membership === null) {
        return (
            <Link href={`/tiers/${offer.id}/membership/create`} className={className}>
                Get the tier {offer.name} for {formatMoney(offer.price, offer.currency)} per month
            </Link>
        );
    }

    if (offer.membership.can_change) {
        return (
            <Link href={`/memberships/${offer.membership.id}/tier/edit`} className={className}>
                Change your membership to the tier {offer.name}
            </Link>
        );
    }

    // A membership that is stopped or behind on a payment first has to run again.
    return (
        <Link href="/support" className={className}>
            Go to your membership to change tier
        </Link>
    );
}
