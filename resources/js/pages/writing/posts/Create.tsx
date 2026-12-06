import { Form, Link } from '@inertiajs/react';

import Field from '../../../components/Field';
import PostReadersField, { type TierOption } from '../../../components/PostReadersField';
import PublishFields from '../../../components/PublishFields';
import RichTextEditor from '../../../components/RichTextEditor';
import SubmitButton from '../../../components/SubmitButton';
import AppLayout from '../../../layouts/AppLayout';

export default function Create({ tiers }: { tiers: TierOption[] }) {
    return (
        <AppLayout>
            <p className="text-sm">
                <Link href="/writing/posts" className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    All posts
                </Link>
            </p>
            <h1 className="text-3xl font-semibold tracking-tight">New post</h1>
            <Form action="/writing/posts" method="post" className="flex flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field label="Title" name="title" maxLength={255} required error={errors.title} />
                        <RichTextEditor label="Text" name="body" error={errors.body} />
                        <PublishFields errors={errors} />
                        <PostReadersField tiers={tiers} error={errors.minimum_tier_id} />
                        <SubmitButton processing={processing}>Add post</SubmitButton>
                    </>
                )}
            </Form>
        </AppLayout>
    );
}
