import { Form, Link } from '@inertiajs/react';

import ChapterAccessField from '../../../components/ChapterAccessField';
import Field from '../../../components/Field';
import PublishFields from '../../../components/PublishFields';
import RichTextEditor from '../../../components/RichTextEditor';
import SubmitButton from '../../../components/SubmitButton';
import AppLayout from '../../../layouts/AppLayout';

interface Props {
    story: {
        id: number;
        title: string;
    };
    tiers: { id: number; name: string }[];
}

export default function Create({ story, tiers }: Props) {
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
            <h1 className="text-3xl font-semibold tracking-tight">New chapter</h1>
            <Form action={`/writing/stories/${story.id}/chapters`} method="post" className="flex flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field label="Title" name="title" maxLength={255} required error={errors.title} />
                        <RichTextEditor label="Text" name="body" error={errors.body} />
                        <PublishFields errors={errors} />
                        <ChapterAccessField tiers={tiers} errors={errors} />
                        <SubmitButton processing={processing}>Add chapter</SubmitButton>
                    </>
                )}
            </Form>
        </AppLayout>
    );
}
