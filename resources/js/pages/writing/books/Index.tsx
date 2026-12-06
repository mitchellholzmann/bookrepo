import { Link } from '@inertiajs/react';

import Cover from '../../../components/Cover';
import AppLayout from '../../../layouts/AppLayout';
import { formatMoney } from '../../../lib/money';

interface Book {
    id: number;
    title: string;
    price: number;
    on_sale: boolean;
    cover_url: string | null;
    /** The titles of the chapters the book begins and ends with. Empty for the first or the last chapter of the story. */
    first_chapter: string | null;
    last_chapter: string | null;
    /** How many chapters are in the book, and how many of those are out. */
    chapters: number;
    chapters_out: number;
}

interface Props {
    story: { id: number; title: string };
    books: Book[];
    currency: string;
}

/** The part of the story that is in a book. */
function part(book: Book) {
    if (book.first_chapter === null && book.last_chapter === null) {
        return 'The whole story';
    }

    if (book.last_chapter === null) {
        return `From ${book.first_chapter} to the end of the story`;
    }

    if (book.first_chapter === null) {
        return `From the beginning of the story up to ${book.last_chapter}`;
    }

    return book.first_chapter === book.last_chapter
        ? book.first_chapter
        : `From ${book.first_chapter} up to ${book.last_chapter}`;
}

function chapterCount(book: Book) {
    if (book.chapters === 0) {
        return 'No chapters yet';
    }

    const chapters = book.chapters === 1 ? 'One chapter' : `${book.chapters} chapters`;

    return book.chapters_out === book.chapters ? chapters : `${chapters}, ${book.chapters_out} out`;
}

export default function Index({ story, books, currency }: Props) {
    const base = `/writing/stories/${story.id}`;

    return (
        <AppLayout>
            <p className="text-sm">
                <Link href={base} className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    {story.title}
                </Link>
            </p>
            <div className="flex items-center justify-between gap-6">
                <h1 className="text-3xl font-semibold tracking-tight">Books</h1>
                <Link
                    href={`${base}/books/create`}
                    className="rounded-md bg-zinc-900 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-zinc-700 focus-visible:outline-2 focus-visible:outline-zinc-900"
                >
                    New book
                </Link>
            </div>
            <p className="max-w-xl text-zinc-600">
                A book is this story, or a part of it, as a file that readers buy once and keep. A long story can be
                sold as several books, one for each volume.
            </p>
            {books.length === 0 ? (
                <p className="text-zinc-600">This story has no books yet.</p>
            ) : (
                <ul className="divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white">
                    {books.map((book) => (
                        <li key={book.id} className="flex items-start gap-4 px-4 py-3">
                            <Cover url={book.cover_url} className="w-12" />
                            <div className="flex min-w-0 grow flex-col gap-1">
                                <Link
                                    href={`${base}/books/${book.id}/edit`}
                                    className="self-start font-medium underline underline-offset-4"
                                >
                                    {book.title}
                                </Link>
                                <span className="text-sm text-zinc-600">{part(book)}</span>
                                <span className="text-sm text-zinc-600">{chapterCount(book)}</span>
                            </div>
                            <div className="flex shrink-0 flex-col items-end gap-1 text-sm">
                                <span>{formatMoney(book.price, currency)}</span>
                                <span className="text-zinc-600">{book.on_sale ? 'On sale' : 'Not on sale'}</span>
                            </div>
                        </li>
                    ))}
                </ul>
            )}
        </AppLayout>
    );
}
