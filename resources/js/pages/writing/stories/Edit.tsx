import { Form, Link } from '@inertiajs/react';

import Cover from '../../../components/Cover';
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
    /** A reader paid for this story or for one of its chapters. */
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
            <section aria-labelledby="cover-heading" className="flex max-w-xl items-start gap-6">
                <Cover url={story.cover_url} emptyText="No cover" />
                <div className="flex flex-col gap-3">
                    <Form
                        action={`/writing/stories/${story.id}/cover`}
                        method="post"
                        resetOnSuccess
                        className="flex flex-col gap-3"
                    >
                        {({ errors, processing }) => (
                            <>
                                <label id="cover-heading" htmlFor="cover" className="text-sm font-medium">
                                    Cover
                                </label>
                                <input
                                    id="cover"
                                    name="cover"
                                    type="file"
                                    accept="image/jpeg,image/png"
                                    required
                                    aria-invalid={errors.cover ? true : undefined}
                                    aria-describedby={errors.cover ? 'cover-hint cover-error' : 'cover-hint'}
                                    className="text-sm file:mr-3 file:rounded-md file:border file:border-zinc-300 file:bg-white file:px-3 file:py-1.5 file:text-sm file:font-medium"
                                />
                                <p id="cover-hint" className="text-sm text-zinc-600">
                                    A JPEG or PNG image of at most 4 MB. It is cropped to an upright shape, two wide by
                                    three high.
                                </p>
                                {errors.cover && (
                                    <p id="cover-error" className="text-sm text-red-700">
                                        {errors.cover}
                                    </p>
                                )}
                                <SubmitButton processing={processing}>Upload</SubmitButton>
                            </>
                        )}
                    </Form>
                    {story.cover_url && (
                        <Form action={`/writing/stories/${story.id}/cover`} method="delete">
                            {({ processing }) => (
                                <button
                                    type="submit"
                                    disabled={processing}
                                    className="cursor-pointer text-sm text-zinc-600 underline underline-offset-4 hover:text-zinc-900 disabled:opacity-60"
                                >
                                    Remove cover
                                </button>
                            )}
                        </Form>
                    )}
                </div>
            </section>
            {bought || given_to ? (
                <section aria-labelledby="delete-heading" className="flex max-w-xl flex-col gap-3">
                    <h2 id="delete-heading" className="text-lg font-semibold tracking-tight">
                        Delete this story
                    </h2>
                    <p className="text-sm text-zinc-600">
                        {bought
                            ? 'This story cannot be deleted, because readers have bought it or chapters of it.'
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
