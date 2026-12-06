import { Form, Link } from '@inertiajs/react';
import { useState } from 'react';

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
    };
}

export default function Edit({ story }: Props) {
    const [deleting, setDeleting] = useState(false);

    return (
        <AppLayout>
            <p className="text-sm">
                <Link
                    href="/writing/stories"
                    className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                >
                    All stories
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
            <section aria-labelledby="delete-heading" className="flex max-w-xl flex-col gap-3">
                <h2 id="delete-heading" className="text-lg font-semibold tracking-tight">
                    Delete this story
                </h2>
                <p className="text-sm text-zinc-600">A deleted story cannot be brought back.</p>
                {deleting ? (
                    <Form action={`/writing/stories/${story.id}`} method="delete" className="flex items-center gap-4">
                        {({ processing }) => (
                            <>
                                <button
                                    type="submit"
                                    disabled={processing}
                                    className="cursor-pointer rounded-md bg-red-700 px-4 py-2 text-sm font-medium text-white outline-offset-2 hover:bg-red-800 focus-visible:outline-2 focus-visible:outline-red-700 disabled:opacity-60"
                                >
                                    Yes, delete it
                                </button>
                                <button
                                    type="button"
                                    onClick={() => setDeleting(false)}
                                    className="cursor-pointer text-sm text-zinc-600 underline underline-offset-4 hover:text-zinc-900"
                                >
                                    Keep it
                                </button>
                            </>
                        )}
                    </Form>
                ) : (
                    <button
                        type="button"
                        onClick={() => setDeleting(true)}
                        className="cursor-pointer self-start rounded-md border border-red-700 px-4 py-2 text-sm font-medium text-red-700 outline-offset-2 hover:bg-red-50 focus-visible:outline-2 focus-visible:outline-red-700"
                    >
                        Delete story
                    </button>
                )}
            </section>
        </AppLayout>
    );
}
