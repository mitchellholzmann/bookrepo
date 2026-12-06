import { Link } from '@inertiajs/react';

import Avatar from '../../components/Avatar';
import BookList, { type BookCard } from '../../components/BookList';
import StoryList, { type StoryCard } from '../../components/StoryList';
import AppLayout from '../../layouts/AppLayout';
import { formatMoney } from '../../lib/money';
import { formatPoints } from '../../lib/points';

interface Props {
    writer: {
        pen_name: string;
        slug: string;
        bio: string | null;
        avatar_url: string | null;
    };
    stories: StoryCard[];
    /** The books of the writer that readers can buy. */
    books: BookCard[];
    /** The tiers a reader can become a member of, from the lowest to the highest. */
    tiers: {
        id: number;
        name: string;
        description: string | null;
        price: number;
        currency: string;
        /** What a member gets every month to put into the chapter goals of the writer. */
        points: number;
    }[];
    /** The tier the reader has with this writer. */
    tier: string | null;
    /** The reader pays this writer for a membership. */
    member: boolean;
    /** Whether the writer can be given money once. */
    donations: boolean;
}

export default function Show({ writer, stories, books, tiers, tier: ownTier, member, donations }: Props) {
    return (
        <AppLayout>
            <div className="flex items-center gap-6">
                <Avatar url={writer.avatar_url} name={writer.pen_name} />
                <h1 className="text-3xl font-semibold tracking-tight">{writer.pen_name}</h1>
            </div>
            {writer.bio ? (
                <p className="whitespace-pre-line text-zinc-700">{writer.bio}</p>
            ) : (
                <p className="text-zinc-500">{writer.pen_name} has not written a bio yet.</p>
            )}
            {stories.length > 0 && (
                <section aria-labelledby="stories-heading" className="flex flex-col gap-4">
                    <h2 id="stories-heading" className="text-lg font-semibold tracking-tight">
                        Stories
                    </h2>
                    <StoryList stories={stories} />
                </section>
            )}
            {books.length > 0 && (
                <section aria-labelledby="books-heading" className="flex flex-col gap-4">
                    <h2 id="books-heading" className="text-lg font-semibold tracking-tight">
                        Books
                    </h2>
                    <p className="text-sm text-zinc-600">
                        Stories as EPUB files for an e-reader or a reading app, to buy once and keep.
                    </p>
                    <BookList books={books} withStory />
                </section>
            )}
            {(tiers.length > 0 || donations) && (
                <section id="support" aria-labelledby="support-heading" className="flex flex-col gap-4">
                    <h2 id="support-heading" className="text-lg font-semibold tracking-tight">
                        Support {writer.pen_name}
                    </h2>
                    {tiers.length > 0 && <Memberships tiers={tiers} ownTier={ownTier} member={member} />}
                    {donations && (
                        <p className="text-zinc-700">
                            {tiers.length > 0
                                ? 'Or give once, without a membership.'
                                : 'You can give once. You do not need an account for it.'}{' '}
                            <Link
                                href={`/writers/${writer.slug}/donations/create`}
                                className="font-medium underline underline-offset-4 hover:text-zinc-900"
                            >
                                Donate
                            </Link>
                        </p>
                    )}
                </section>
            )}
        </AppLayout>
    );
}

function Memberships({ tiers, ownTier, member }: Pick<Props, 'tiers' | 'member'> & { ownTier: string | null }) {
    return (
        <>
            <p className="text-zinc-700">
                {ownTier
                    ? `You have the tier ${ownTier}.`
                    : 'Become a member and pay every month. You can stop whenever you like.'}
                {member && (
                    <>
                        {' '}
                        <Link href="/support" className="underline underline-offset-4 hover:text-zinc-900">
                            See or stop your membership
                        </Link>
                    </>
                )}
            </p>
            <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                {tiers.map((tier) => (
                    <li key={tier.id} className="flex items-center justify-between gap-4 px-4 py-3">
                        <div className="flex min-w-0 flex-col">
                            <span className="font-medium">{tier.name}</span>
                            <span className="text-sm text-zinc-600">
                                {formatMoney(tier.price, tier.currency)} per month
                                {tier.points > 0 && `, with ${formatPoints(tier.points)} for chapter goals`}
                            </span>
                            {tier.description && (
                                <span className="text-sm whitespace-pre-line text-zinc-600">{tier.description}</span>
                            )}
                        </div>
                        {!ownTier && (
                            <Link
                                href={`/tiers/${tier.id}/membership/create`}
                                className="shrink-0 rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900"
                            >
                                Become a member
                                <span className="sr-only">: the tier {tier.name}</span>
                            </Link>
                        )}
                    </li>
                ))}
            </ul>
        </>
    );
}
