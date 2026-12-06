import { Form, Link } from '@inertiajs/react';

import CoverForm from '../../../components/CoverForm';
import DeleteSection from '../../../components/DeleteSection';
import Field from '../../../components/Field';
import SelectField from '../../../components/SelectField';
import SubmitButton from '../../../components/SubmitButton';
import TextAreaField from '../../../components/TextAreaField';
import AppLayout from '../../../layouts/AppLayout';
import { storyStatusLabels, type StoryStatus } from '../../../lib/storyStatus';

interface Props {
    story: {
        id: number;
        title: string;
        synopsis: string | null;
        status: StoryStatus;
        cover_url: string | null;
    };
    /** A reader paid for this story, for one of its chapters or for a book of it. */
    bought: boolean;
    /** Someone gave for the chapter goals of this story. */
    given_to: boolean;
}

export default function Edit({ story, bought, given_to }: Props) {
    return (
        <AppLayout>
            <p className="text-sm">
                <Link
                    href={`/writing/stories/${story.id}`}
                    className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                >
                    Back to the story
                </Link>
            </p>
            <h1 className="text-3xl font-semibold tracking-tight">{story.title}</h1>
            <Form action={`/writing/stories/${story.id}`} method="put" className="flex max-w-xl flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field
                            label="Title"
                            name="title"
                            defaultValue={story.title}
                            maxLength={255}
                            required
                            error={errors.title}
                        />
                        <TextAreaField
                            label="Synopsis"
                            name="synopsis"
                            defaultValue={story.synopsis ?? ''}
                            maxLength={2000}
                            rows={8}
                            error={errors.synopsis}
                        />
                        <SelectField
                            label="Status"
                            name="status"
                            defaultValue={story.status}
                            options={storyStatusLabels}
                            error={errors.status}
                        />
                        <SubmitButton processing={processing}>Save</SubmitButton>
                    </>
                )}
            </Form>
            <CoverForm action={`/writing/stories/${story.id}/cover`} url={story.cover_url} />
            {bought || given_to ? (
                <section aria-labelledby="delete-heading" className="flex max-w-xl flex-col gap-3">
                    <h2 id="delete-heading" className="text-lg font-semibold tracking-tight">
                        Delete this story
                    </h2>
                    <p className="text-sm text-zinc-600">
                        {bought
                            ? 'This story cannot be deleted, because readers have bought it, chapters of it or a book of it.'
                            : 'This story cannot be deleted, because readers gave to its chapter goals.'}
                    </p>
                </section>
            ) : (
                <DeleteSection
                    action={`/writing/stories/${story.id}`}
                    heading="Delete this story"
                    warning="A deleted story cannot be brought back."
                    label="Delete story"
                />
            )}
        </AppLayout>
    );
}
