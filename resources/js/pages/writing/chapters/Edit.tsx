import { Form, Link } from '@inertiajs/react';

import ChapterAccessField, { type ChapterAccess } from '../../../components/ChapterAccessField';
import DeleteSection from '../../../components/DeleteSection';
import Field from '../../../components/Field';
import PublishFields from '../../../components/PublishFields';
import RichTextEditor from '../../../components/RichTextEditor';
import SubmitButton from '../../../components/SubmitButton';
import AppLayout from '../../../layouts/AppLayout';
import type { PublishState } from '../../../lib/publishState';

interface Props {
    story: {
        id: number;
        title: string;
    };
    chapter: {
        id: number;
        title: string;
        body: string;
        state: PublishState;
        published_at: string | null;
        access: ChapterAccess;
        minimum_tier_id: number | null;
    };
    tiers: { id: number; name: string }[];
    /** A reader paid for this chapter by itself. */
    bought: boolean;
    /** A book of the story begins or ends with this chapter. */
    marks_a_book: boolean;
}

export default function Edit({ story, chapter, tiers, bought, marks_a_book }: Props) {
    return (
        <AppLayout>
            <p className="text-sm">
                <Link
                    href={`/writing/stories/${story.id}`}
                    className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                >
                    {story.title}
                </Link>
            </p>
            <h1 className="text-3xl font-semibold tracking-tight">{chapter.title}</h1>
            <Form
                action={`/writing/stories/${story.id}/chapters/${chapter.id}`}
                method="put"
                className="flex flex-col gap-4"
            >
                {({ errors, processing }) => (
                    <>
                        <Field
                            label="Title"
                            name="title"
                            defaultValue={chapter.title}
                            maxLength={255}
                            required
                            error={errors.title}
                        />
                        <RichTextEditor label="Text" name="body" defaultValue={chapter.body} error={errors.body} />
                        <PublishFields state={chapter.state} publishedAt={chapter.published_at} errors={errors} />
                        <ChapterAccessField
                            access={chapter.access}
                            minimumTierId={chapter.minimum_tier_id}
                            tiers={tiers}
                            errors={errors}
                        />
                        <SubmitButton processing={processing}>Save</SubmitButton>
                    </>
                )}
            </Form>
            {bought || marks_a_book ? (
                <section aria-labelledby="delete-heading" className="flex max-w-xl flex-col gap-3">
                    <h2 id="delete-heading" className="text-lg font-semibold tracking-tight">
                        Delete this chapter
                    </h2>
                    <p className="text-sm text-zinc-600">
                        {bought
                            ? 'This chapter cannot be deleted, because readers have bought it.'
                            : 'This chapter cannot be deleted, because a book begins or ends with it. Pick another chapter in the book first.'}
                    </p>
                </section>
            ) : (
                <DeleteSection
                    action={`/writing/stories/${story.id}/chapters/${chapter.id}`}
                    heading="Delete this chapter"
                    warning="A deleted chapter cannot be brought back."
                    label="Delete chapter"
                />
            )}
        </AppLayout>
    );
}
