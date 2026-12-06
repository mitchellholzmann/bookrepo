import { Link } from '@inertiajs/react';

import Cover from '../../../components/Cover';
import AppLayout from '../../../layouts/AppLayout';
import { formatMoney } from '../../../lib/money';

interface Props {
    book: {
        id: number;
        title: string;
        price: number;
        cover_url: string | null;
    };
    story: { title: string; slug: string };
    writer: { pen_name: string; slug: string };
    /** The chapters in the book now, in reading order. */
    chapters: { id: number; title: string }[];
    currency: string;
    /** Readers can buy the book. Its writer sees this page before that, and a reader who has it also after that. */
    for_sale: boolean;
    /** The reader bought the book. */
    owned: boolean;
    /** The reader gets the file: they bought the book, wrote it or look after the site. */
    download: boolean;
}

export default function Show({ book, story, writer, chapters, currency, for_sale, owned, download }: Props) {
    const address = `/stories/${story.slug}/books/${book.id}`;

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
            {!for_sale && (
                <p role="status" className="max-w-xl rounded-md border border-zinc-300 bg-white px-4 py-3 text-sm">
                    {owned
                        ? 'This book is not sold at the moment. It stays yours.'
                        : 'Readers do not see this book yet. They do once it is on sale, one of its chapters is out and the site takes payments.'}
                </p>
            )}
            <div className="flex items-start gap-6">
                <Cover url={book.cover_url} className="w-32" />
                <div className="flex flex-col gap-2">
                    <h1 className="text-3xl font-semibold tracking-tight">{book.title}</h1>
                    <p className="text-sm text-zinc-600">
                        By{' '}
                        <Link
                            href={`/writers/${writer.slug}`}
                            className="font-medium text-zinc-900 underline underline-offset-4"
                        >
                            {writer.pen_name}
                        </Link>
                    </p>
                    {owned ? (
                        <p className="text-lg font-semibold">This book is yours</p>
                    ) : (
                        <p className="text-lg font-semibold">{formatMoney(book.price, currency)}</p>
                    )}
                    <p className="max-w-md text-sm text-zinc-600">
                        {owned
                            ? 'Download the EPUB file for your e-reader or reading app as often as you like. You always get the book as it is now. Its chapters are yours to read here as well.'
                            : 'An EPUB file for an e-reader or a reading app, to buy once and keep.'}
                    </p>
                    {for_sale && !download && (
                        <Link
                            href={`${address}/purchase/create`}
                            className="mt-1 self-start rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900"
                        >
                            Buy this book
                        </Link>
                    )}
                    {download && (
                        // A plain link, because the browser saves the file instead of opening a page.
                        <a
                            href={`${address}/file`}
                            download
                            className="mt-1 self-start rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900"
                        >
                            Download the EPUB
                        </a>
                    )}
                </div>
            </div>
            <section aria-labelledby="chapters-heading" className="flex flex-col gap-4">
                <h2 id="chapters-heading" className="text-lg font-semibold tracking-tight">
                    In this book
                </h2>
                {chapters.length === 0 ? (
                    <p className="text-zinc-600">No chapter in this book is out yet.</p>
                ) : (
                    <ol className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                        {chapters.map((chapter, index) => (
                            <li key={chapter.id} className="flex items-baseline gap-4 px-4 py-3">
                                <span className="w-6 shrink-0 text-right text-sm text-zinc-500 tabular-nums">
                                    {index + 1}
                                </span>
                                <Link
                                    href={`/stories/${story.slug}/chapters/${chapter.id}`}
                                    className="min-w-0 flex-1 font-medium underline-offset-4 hover:underline"
                                >
                                    {chapter.title}
                                </Link>
                            </li>
                        ))}
                    </ol>
                )}
            </section>
        </AppLayout>
    );
}
