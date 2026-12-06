import { Link, usePage } from '@inertiajs/react';

import TierOfferLink, { type TierOffer } from '../../components/TierOfferLink';
import AppLayout from '../../layouts/AppLayout';
import { formatDate } from '../../lib/dates';

interface Props {
    post: {
        title: string;
        preview: string;
        published_at: string;
    };
    writer: {
        pen_name: string;
        slug: string;
    };
    tier: string;
    /** The tier a reader can pay for every month to read the post. Empty when no tier that opens it is sold. */
    tier_offer: TierOffer | null;
}

export default function Locked({ post, writer, tier, tier_offer: tierOffer }: Props) {
    const { auth } = usePage().props;

    return (
        <AppLayout>
            <p className="text-sm">
                <Link href="/blog" className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    Blog
                </Link>
            </p>
            <article className="flex flex-col gap-8">
                <header className="flex flex-col gap-2">
                    <h1 className="text-3xl font-semibold tracking-tight">{post.title}</h1>
                    <p className="text-sm text-zinc-600">
                        <time dateTime={post.published_at}>{formatDate(post.published_at)}</time>, by{' '}
                        <Link
                            href={`/writers/${writer.slug}`}
                            className="font-medium text-zinc-900 underline underline-offset-4"
                        >
                            {writer.pen_name}
                        </Link>
                    </p>
                </header>
                {post.preview && (
                    // The first words of the post, with the formatting taken out on the server.
                    <p
                        className="mask-b-from-20% text-lg leading-relaxed"
                        dangerouslySetInnerHTML={{ __html: post.preview }}
                    />
                )}
                <section
                    aria-labelledby="locked-heading"
                    className="flex flex-col gap-2 rounded-lg border border-zinc-200 bg-white p-6"
                >
                    <h2 id="locked-heading" className="text-lg font-semibold tracking-tight">
                        This post is for supporters
                    </h2>
                    <p className="text-zinc-700">It is kept for readers with the tier {tier}.</p>
                    {tierOffer !== null && (
                        <div className="my-2 flex">
                            <TierOfferLink offer={tierOffer} />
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
        </AppLayout>
    );
}
