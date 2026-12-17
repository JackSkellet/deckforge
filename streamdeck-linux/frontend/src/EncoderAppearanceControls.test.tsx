// @vitest-environment jsdom
import {afterEach,expect,it,vi} from 'vitest';
import {cleanup,fireEvent,render,screen,waitFor} from '@testing-library/react';
import {EncoderAppearanceControls} from './EncoderAppearanceControls';
import type {Slot} from './model';
afterEach(cleanup);
const slot={context:'nested-dial',raw:{Encoder:{background:'original.png',IconVisible:true,Future:42}}} as unknown as Slot;
it('uses the exact action context and saved field value for mutations',async()=>{
 const run=vi.fn(async()=>true),crop=vi.fn();render(<EncoderAppearanceControls slot={slot} run={run} onCustomize={crop}/>);
 fireEvent.click(screen.getByText('Customize background…'));expect(crop).toHaveBeenCalledOnce();
 fireEvent.click(screen.getByLabelText('Show feedback icon'));expect(run).toHaveBeenLastCalledWith({command:'encoder_appearance',context:'nested-dial',field:'IconVisible',expected:true,value:false});
 const remove=screen.getByText('Remove background') as HTMLButtonElement;
 expect(remove.disabled).toBe(true);
 fireEvent.click(remove);expect(run).toHaveBeenCalledTimes(1);
 await waitFor(()=>expect(remove.disabled).toBe(false));
 fireEvent.click(remove);expect(run).toHaveBeenLastCalledWith({command:'encoder_appearance',context:'nested-dial',field:'background',expected:'original.png',value:null});
 expect(slot.raw.Encoder.Future).toBe(42);
});
it('does not mutate disabled actions and cannot remove an absent background',()=>{
 const run=vi.fn(async()=>true),crop=vi.fn();const view=render(<EncoderAppearanceControls slot={slot} disabled run={run} onCustomize={crop}/>);
 fireEvent.click(screen.getByText('Customize background…'));fireEvent.click(screen.getByText('Remove background'));fireEvent.click(screen.getByLabelText('Show feedback icon'));
 expect(run).not.toHaveBeenCalled();expect(crop).not.toHaveBeenCalled();
 view.rerender(<EncoderAppearanceControls slot={{...slot,raw:{}}} run={run} onCustomize={crop}/>);
 expect((screen.getByText('Remove background') as HTMLButtonElement).disabled).toBe(true);
});
