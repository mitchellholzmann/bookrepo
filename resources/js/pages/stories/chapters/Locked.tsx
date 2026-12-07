import { Link, usePage } from '@inertiajs/react';

import ChapterNav, { type Neighbour } from '../../../components/ChapterNav';
import TierOfferLink, { type TierOffer } from '../../../components/TierOfferLink';
import AppLayout from '../../../layouts/AppLayout';
import { lockSentence, type Lock } from '../../../lib/locks';
import { formatMoney } from '../../../lib/money';

interface Props {
    story: {
        title: string;
        slug: string;
    };
    chapter: {
        id: number;
        number: number;
        title: string;
        preview: string;
    };
    lock: Lock;
    open_to: string | null;
    /** The tier a reader can pay for every month to read on. Empty when no tier that opens the chapter is sold. */
    tier_offer: TierOffer | null;
    /** What a reader can pay once to read on, in cents. Empty for what is not sold. */
    offers: {
        chapter: number | null;
        story: number | null;
        /** The books with this chapter in them. Such a book opens the chapter too. */
        books: { id: number; title: string; price: number }[];
        currency: string;
    };
    previous: Neighbour | null;
    next: Neighbour | null;
}

export default function Locked({
    story,
    chapter,
    lock,
    open_to: openTo,
    tier_offer: tierOffer,
    offers,
    previous,
    next,
}: Props) {
    const { auth } = usePage().props;

    return (
        <AppLayout>
            <p className="text-sm">
                <Link
                    href={`/stories/${story.slug}`}
                    className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                >
                    {story.title}
                </Link>
            </p>
            <article className="flex flex-col gap-8">
                <header className="flex flex-col gap-1">
                    <p className="text-sm text-zinc-600">Chapter {chapter.number}</p>
                    <h1 className="text-3xl font-semibold tracking-tight">{chapter.title}</h1>
                </header>
                {chapter.preview && (
                    // The first words of the chapter, with the formatting taken out on the server.
                    <p
                        className="mask-b-from-20% text-lg leading-relaxed"
                        dangerouslySetInnerHTML={{ __html: chapter.preview }}
                    />
                )}
                <section
                    aria-labelledby="locked-heading"
                    className="flex flex-col gap-2 rounded-lg border border-zinc-200 bg-white p-6"
                >
                    <h2 id="locked-heading" className="text-lg font-semibold tracking-tight">
                        {'tier' in lock ? 'This chapter is for supporters' : 'This chapter is not open to you yet'}
                    </h2>
                    <p className="text-zinc-700">{lockSentence(lock)}</p>
                    {openTo && !('tier' in lock) && (
                        <p className="text-zinc-700">Readers with the tier {openTo} can read it now.</p>
                    )}
                    {(tierOffer !== null ||
                        offers.chapter !== null ||
                        offers.story !== null ||
                        offers.books.length > 0) && (
                        <div className="my-2 flex flex-wrap items-center gap-x-6 gap-y-3">
                            {offers.chapter !== null && (
                                <Link
                                    href={`/stories/${story.slug}/chapters/${chapter.id}/purchase/create`}
                                    className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900"
                                >
                                    Buy this chapter for {formatMoney(offers.chapter, offers.currency)}
                                </Link>
                            )}
                            {tierOffer !== null && <TierOfferLink offer={tierOffer} quiet={offers.chapter !== null} />}
                            {offers.story !== null && (
                                <Link
                                    href={`/stories/${story.slug}/purchase/create`}
                                    className="text-sm font-medium text-zinc-900 underline underline-offset-4"
                                >
                                    Buy the whole story for {formatMoney(offers.story, offers.currency)}
                                </Link>
                            )}
                            {offers.books.map((book) => (
                                <Link
                                    key={book.id}
                                    href={`/stories/${story.slug}/books/${book.id}`}
                                    className="text-sm font-medium text-zinc-900 underline underline-offset-4"
                                >
                                    Get it in the book {book.title} for {formatMoney(book.price, offers.currency)}
                                </Link>
                            ))}
                        </div>
                    )}
                    {!auth.user && (
                        <p className="text-zinc-700">
                            Do you have a tier?{' '}
                            <Link href="/login" className="font-medium text-zinc-900 underline underline-offset-4">
                                Log in
                            </Link>{' '}
                            to read on.
                        </p>
                    )}
                </section>
            </article>
            <ChapterNav story={story.slug} previous={previous} next={next} />
        </AppLayout>
    );
}
