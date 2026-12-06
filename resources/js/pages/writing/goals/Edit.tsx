import { Form, Link } from '@inertiajs/react';

import DeleteSection from '../../../components/DeleteSection';
import GoalFields from '../../../components/GoalFields';
import SelectField from '../../../components/SelectField';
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
        chapter_id: number | null;
        /** Readers gave to the goal and did not get its chapter yet. */
        can_be_cancelled: boolean;
        cancelled_at: string | null;
        /** How many contributions still count for the goal. For a cancelled goal they are on their way back. */
        to_give_back: number;
    };
    /** The chapters the goal can get, once readers brought it together. */
    chapters: { id: number; title: string }[] | null;
}

export default function Edit({ story, goal, chapters }: Props) {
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
            {chapters && (
                <section aria-labelledby="chapter-heading" className="flex max-w-xl flex-col gap-4">
                    <h2 id="chapter-heading" className="text-lg font-semibold tracking-tight">
                        The chapter of this goal
                    </h2>
                    <p className="text-sm text-zinc-600">
                        Readers brought this goal together. Until its chapter is out, the page of the story says that
                        you are working on it. The chapter thanks the readers who gave and wanted to be named.
                    </p>
                    <Form action={`${goals}/${goal.id}/chapter`} method="put" className="flex flex-col gap-4">
                        {({ errors, processing }) => (
                            <>
                                <SelectField
                                    label="Chapter"
                                    name="chapter"
                                    defaultValue={goal.chapter_id ?? ''}
                                    options={[
                                        ['', 'No chapter yet'],
                                        ...chapters.map((chapter): [string, string] => [
                                            String(chapter.id),
                                            chapter.title,
                                        ]),
                                    ]}
                                    error={errors.chapter}
                                />
                                <SubmitButton processing={processing}>Save chapter</SubmitButton>
                            </>
                        )}
                    </Form>
                </section>
            )}
            {goal.can_be_cancelled && (
                <section aria-labelledby="cancel-heading" className="flex max-w-xl flex-col gap-3">
                    <h2 id="cancel-heading" className="text-lg font-semibold tracking-tight">
                        Cancel this goal
                    </h2>
                    <p className="text-sm text-zinc-600">
                        When the chapter is not going to come, cancel the goal. What readers gave for it goes back to
                        them.
                    </p>
                    <Link
                        href={`${goals}/${goal.id}/cancellation/create`}
                        className="self-start rounded-md border border-red-700 px-4 py-2 text-sm font-medium text-red-700 outline-offset-2 hover:bg-red-50 focus-visible:outline-2 focus-visible:outline-red-700"
                    >
                        Cancel goal
                    </Link>
                </section>
            )}
            {goal.cancelled_at !== null && (
                <section aria-labelledby="cancelled-heading" className="flex max-w-xl flex-col gap-3">
                    <h2 id="cancelled-heading" className="text-lg font-semibold tracking-tight">
                        This goal is cancelled
                    </h2>
                    {goal.to_give_back === 0 ? (
                        <p className="text-sm text-zinc-600">Everything readers gave for it went back to them.</p>
                    ) : (
                        <Form action={`${goals}/${goal.id}/cancellation`} method="post" className="flex flex-col gap-3">
                            {({ processing, errors }) => (
                                <>
                                    <p className="text-sm text-zinc-600">
                                        {goal.to_give_back === 1
                                            ? 'One contribution is still on its way back.'
                                            : `${goal.to_give_back} contributions are still on their way back.`}{' '}
                                        That takes a moment. When it stays like this, look at the payments in Stripe, or
                                        try again here.
                                    </p>
                                    {errors.goal && (
                                        <p role="alert" className="text-sm text-red-700">
                                            {errors.goal}
                                        </p>
                                    )}
                                    <SubmitButton processing={processing}>Try again</SubmitButton>
                                </>
                            )}
                        </Form>
                    )}
                </section>
            )}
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
