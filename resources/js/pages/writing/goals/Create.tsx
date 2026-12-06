import { Form, Link } from '@inertiajs/react';

import GoalFields from '../../../components/GoalFields';
import SubmitButton from '../../../components/SubmitButton';
import AppLayout from '../../../layouts/AppLayout';

interface Props {
    story: { id: number; title: string };
    currency: string;
}

export default function Create({ story, currency }: Props) {
    const goals = `/writing/stories/${story.id}/goals`;

    return (
        <AppLayout>
            <p className="text-sm">
                <Link href={goals} className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    Chapter goals of {story.title}
                </Link>
            </p>
            <h1 className="text-3xl font-semibold tracking-tight">New chapter goal</h1>
            <p className="max-w-xl text-zinc-600">A new goal goes to the end of the queue.</p>
            <Form action={goals} method="post" className="flex max-w-xl flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <GoalFields currency={currency} errors={errors} />
                        <SubmitButton processing={processing}>Add goal</SubmitButton>
                    </>
                )}
            </Form>
        </AppLayout>
    );
}
