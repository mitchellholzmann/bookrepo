import { Form, Link } from '@inertiajs/react';

import DeleteSection from '../../../components/DeleteSection';
import Field from '../../../components/Field';
import RichTextEditor from '../../../components/RichTextEditor';
import SubmitButton from '../../../components/SubmitButton';
import AppLayout from '../../../layouts/AppLayout';

interface Props {
    story: {
        id: number;
        title: string;
    };
    chapter: {
        id: number;
        title: string;
        body: string;
    };
}

export default function Edit({ story, chapter }: Props) {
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
                        <SubmitButton processing={processing}>Save</SubmitButton>
                    </>
                )}
            </Form>
            <DeleteSection
                action={`/writing/stories/${story.id}/chapters/${chapter.id}`}
                heading="Delete this chapter"
                warning="A deleted chapter cannot be brought back."
                label="Delete chapter"
            />
        </AppLayout>
    );
}
