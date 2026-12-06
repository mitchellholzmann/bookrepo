import { Form, Link } from '@inertiajs/react';

import BookFields, { type BookChapter } from '../../../components/BookFields';
import BookFileForm from '../../../components/BookFileForm';
import CoverForm from '../../../components/CoverForm';
import DeleteSection from '../../../components/DeleteSection';
import SubmitButton from '../../../components/SubmitButton';
import AppLayout from '../../../layouts/AppLayout';

interface Props {
    story: { id: number; title: string };
    book: {
        id: number;
        title: string;
        price: number;
        first_chapter_id: number | null;
        last_chapter_id: number | null;
        on_sale: boolean;
        language: string;
        cover_url: string | null;
        /** The writer uploaded a file of their own, which readers get. */
        own_file: boolean;
        /** How many chapters in the book are out. */
        chapters_out: number;
    };
    chapters: BookChapter[];
    currency: string;
    /** A reader paid for this book. */
    bought: boolean;
}

export default function Edit({ story, book, chapters, currency, bought }: Props) {
    const books = `/writing/stories/${story.id}/books`;

    return (
        <AppLayout>
            <p className="text-sm">
                <Link href={books} className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    Books of {story.title}
                </Link>
            </p>
            <h1 className="text-3xl font-semibold tracking-tight">{book.title}</h1>
            <Form action={`${books}/${book.id}`} method="put" className="flex max-w-xl flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <BookFields book={book} chapters={chapters} currency={currency} errors={errors} />
                        <SubmitButton processing={processing}>Save</SubmitButton>
                    </>
                )}
            </Form>
            <CoverForm action={`${books}/${book.id}/cover`} url={book.cover_url} />
            <BookFileForm action={`${books}/${book.id}/file`} ownFile={book.own_file} chaptersOut={book.chapters_out} />
            {bought ? (
                <section aria-labelledby="delete-heading" className="flex max-w-xl flex-col gap-3">
                    <h2 id="delete-heading" className="text-lg font-semibold tracking-tight">
                        Delete this book
                    </h2>
                    <p className="text-sm text-zinc-600">
                        This book cannot be deleted, because readers have bought it. Take it off sale to stop selling
                        it. The readers who have it keep it.
                    </p>
                </section>
            ) : (
                <DeleteSection
                    action={`${books}/${book.id}`}
                    heading="Delete this book"
                    warning="A deleted book cannot be brought back."
                    label="Delete book"
                />
            )}
        </AppLayout>
    );
}
