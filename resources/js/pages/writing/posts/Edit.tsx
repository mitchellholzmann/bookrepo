import { Form, Link } from '@inertiajs/react';

import DeleteSection from '../../../components/DeleteSection';
import Field from '../../../components/Field';
import PostReadersField, { type TierOption } from '../../../components/PostReadersField';
import PublishFields from '../../../components/PublishFields';
import RichTextEditor from '../../../components/RichTextEditor';
import SubmitButton from '../../../components/SubmitButton';
import AppLayout from '../../../layouts/AppLayout';
import type { PublishState } from '../../../lib/publishState';

interface Props {
    post: {
        id: number;
        title: string;
        body: string;
        state: PublishState;
        published_at: string | null;
        minimum_tier_id: number | null;
    };
    tiers: TierOption[];
}

export default function Edit({ post, tiers }: Props) {
    return (
        <AppLayout>
            <p className="text-sm">
                <Link href="/writing/posts" className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    All posts
                </Link>
            </p>
            <h1 className="text-3xl font-semibold tracking-tight">{post.title}</h1>
            <Form action={`/writing/posts/${post.id}`} method="put" className="flex flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field
                            label="Title"
                            name="title"
                            defaultValue={post.title}
                            maxLength={255}
                            required
                            error={errors.title}
                        />
                        <RichTextEditor label="Text" name="body" defaultValue={post.body} error={errors.body} />
                        <PublishFields state={post.state} publishedAt={post.published_at} errors={errors} />
                        <PostReadersField
                            minimumTierId={post.minimum_tier_id}
                            tiers={tiers}
                            error={errors.minimum_tier_id}
                        />
                        <SubmitButton processing={processing}>Save</SubmitButton>
                    </>
                )}
            </Form>
            <DeleteSection
                action={`/writing/posts/${post.id}`}
                heading="Delete this post"
                warning="A deleted post cannot be brought back."
                label="Delete post"
            />
        </AppLayout>
    );
}
