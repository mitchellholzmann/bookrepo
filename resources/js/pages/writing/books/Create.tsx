import { Form, Link } from '@inertiajs/react';

import BookFields, { type BookChapter } from '../../../components/BookFields';
import SubmitButton from '../../../components/SubmitButton';
import AppLayout from '../../../layouts/AppLayout';

interface Props {
    story: { id: number; title: string };
    chapters: BookChapter[];
    currency: string;
}

export default function Create({ story, chapters, currency }: Props) {
    const books = `/writing/stories/${story.id}/books`;

    return (
        <AppLayout>
            <p className="text-sm">
                <Link href={books} className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    Books of {story.title}
                </Link>
            </p>
            <h1 className="text-3xl font-semibold tracking-tight">New book</h1>
            <p className="max-w-xl text-zinc-600">You give the book its cover after you added it.</p>
            <Form action={books} method="post" className="flex max-w-xl flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <BookFields chapters={chapters} currency={currency} errors={errors} />
                        <SubmitButton processing={processing}>Add book</SubmitButton>
                    </>
                )}
            </Form>
        </AppLayout>
    );
}
