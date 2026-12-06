import { Form, Link } from '@inertiajs/react';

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
        </AppLayout>
    );
}
