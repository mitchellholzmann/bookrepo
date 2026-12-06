import { Link } from '@inertiajs/react';

import Cover from '../../components/Cover';
import AppLayout from '../../layouts/AppLayout';

interface Book {
    id: number;
    title: string;
    cover_url: string | null;
    story: { title: string; slug: string };
    /** The pen name of the writer of the story. */
    writer: string;
}

export default function Index({ books }: { books: Book[] }) {
    return (
        <AppLayout>
            <header className="flex flex-col gap-2">
                <h1 className="text-3xl font-semibold tracking-tight">Your books</h1>
                {books.length > 0 && (
                    <p className="max-w-xl text-zinc-600">
                        Download a book as often as you like. You always get it as it is now, so also with what its
                        writer changed since you bought it.
                    </p>
                )}
            </header>
            {books.length > 0 ? (
                <ul className="flex flex-col gap-6">
                    {books.map((book) => {
                        const address = `/stories/${book.story.slug}/books/${book.id}`;

                        return (
                            <li key={book.id} className="flex items-start gap-5">
                                <Cover url={book.cover_url} className="w-20" />
                                <div className="flex min-w-0 flex-col gap-1">
                                    <Link
                                        href={address}
                                        className="self-start text-lg font-semibold tracking-tight underline-offset-4 hover:underline"
                                    >
                                        {book.title}
                                    </Link>
                                    <p className="text-sm text-zinc-600">
                                        {book.story.title}, by {book.writer}
                                    </p>
                                    {/* A plain link, because the browser saves the file instead of opening a page. */}
                                    <a
                                        href={`${address}/file`}
                                        download
                                        className="self-start text-sm font-medium text-zinc-900 underline underline-offset-4"
                                    >
                                        Download the EPUB
                                    </a>
                                </div>
                            </li>
                        );
                    })}
                </ul>
            ) : (
                <p className="text-zinc-600">
                    You have no books yet. A book you buy shows up here, to download whenever you like.
                </p>
            )}
        </AppLayout>
    );
}
