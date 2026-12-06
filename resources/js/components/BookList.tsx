import { Link } from '@inertiajs/react';

import { formatMoney } from '../lib/money';
import Cover from './Cover';

export interface BookCard {
    id: number;
    title: string;
    price: number;
    currency: string;
    cover_url: string | null;
    story: { title: string; slug: string };
    /** How many chapters are in the book now. */
    chapters: number;
}

interface Props {
    books: BookCard[];
    /** Name the story of each book, on a page that lists books of more than one story. */
    withStory?: boolean;
}

export default function BookList({ books, withStory = false }: Props) {
    return (
        <ul className="flex flex-col gap-6">
            {books.map((book) => (
                <li key={book.id} className="flex items-start gap-5">
                    <Cover url={book.cover_url} className="w-20" />
                    <div className="flex min-w-0 flex-col gap-1">
                        <Link
                            href={`/stories/${book.story.slug}/books/${book.id}`}
                            className="self-start text-lg font-semibold tracking-tight underline-offset-4 hover:underline"
                        >
                            {book.title}
                        </Link>
                        <p className="text-sm text-zinc-600">
                            {withStory && `${book.story.title}, `}
                            {book.chapters === 1 ? 'one chapter' : `${book.chapters} chapters`}
                        </p>
                        <p className="text-sm font-medium">{formatMoney(book.price, book.currency)}</p>
                    </div>
                </li>
            ))}
        </ul>
    );
}
