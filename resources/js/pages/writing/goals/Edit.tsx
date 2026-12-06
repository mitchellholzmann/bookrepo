import { Form, Link } from '@inertiajs/react';

import DeleteSection from '../../../components/DeleteSection';
import GoalFields from '../../../components/GoalFields';
import SubmitButton from '../../../components/SubmitButton';
import AppLayout from '../../../layouts/AppLayout';

interface Props {
    story: { id: number; title: string };
    goal: {
        id: number;
        title: string;
        description: string | null;
        target: number;
        minimum: number;
        currency: string;
        /** Readers gave to this goal, so its amount stays and it cannot be deleted. */
        has_money: boolean;
    };
}

export default function Edit({ story, goal }: Props) {
    const goals = `/writing/stories/${story.id}/goals`;

    return (
        <AppLayout>
            <p className="text-sm">
                <Link href={goals} className="text-zinc-600 underline underline-offset-4 hover:text-zinc-900">
                    Chapter goals of {story.title}
                </Link>
            </p>
            <h1 className="text-3xl font-semibold tracking-tight">{goal.title}</h1>
            <Form action={`${goals}/${goal.id}`} method="put" className="flex max-w-xl flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <GoalFields goal={goal} currency={goal.currency} errors={errors} fixedAmount={goal.has_money} />
                        <SubmitButton processing={processing}>Save</SubmitButton>
                    </>
                )}
            </Form>
            {goal.has_money ? (
                <p className="max-w-xl text-sm text-zinc-600">Readers gave to this goal, so it cannot be deleted.</p>
            ) : (
                <DeleteSection
                    action={`${goals}/${goal.id}`}
                    heading="Delete this goal"
                    warning="A deleted goal cannot be brought back."
                    label="Delete goal"
                />
            )}
        </AppLayout>
    );
}
